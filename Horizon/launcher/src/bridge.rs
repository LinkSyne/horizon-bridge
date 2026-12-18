use super::*;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

enum Event {
    Found(u8),
    Ready,
    Error(String),
}
pub(super) struct Bridge {
    pub open: bool,
    pub waiting: bool,
    selected: String,
    status: String,
    initial: bool,
    choices: u8,
    task: Option<Receiver<Event>>,
    until: Option<Instant>,
}
impl Default for Bridge {
    fn default() -> Self {
        Self {
            open: true,
            waiting: false,
            selected: instances::DEFAULT.into(),
            status: String::new(),
            initial: true,
            choices: 0,
            task: None,
            until: None,
        }
    }
}
fn data() -> PathBuf {
    backend::game_home().parent().unwrap().to_path_buf()
}
fn resources() -> PathBuf {
    let path = data().join("resources");
    if path.join("horizon-resources.json").is_file() {
        return path;
    }
    let old = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("HorizonLegacy263/resources");
    if old.join("horizon-resources.json").is_file() {
        old
    } else {
        path
    }
}
fn available() -> bool {
    resources().join("horizon-resources.json").is_file()
}
fn helper(args: &[&str]) -> Result<i32, String> {
    use std::os::windows::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let base = exe.parent().unwrap();
    std::fs::create_dir_all(data()).map_err(|e| e.to_string())?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(data().join("bridge.log"))
        .map_err(|e| e.to_string())?;
    std::process::Command::new(base.join("runtime/bin/java.exe"))
        .current_dir(base)
        .creation_flags(0x08000000)
        .args(["-jar", "app/Bridge.jar"])
        .args(args)
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .status()
        .map_err(|e| e.to_string())?
        .code()
        .ok_or("Java остановлена".into())
}

impl Bridge {
    pub(super) fn intro(&self) -> bool {
        self.initial || self.task.is_some() || (!available() && self.choices & 24 == 0)
    }
    pub fn started(&mut self) {
        self.open = true;
        self.status = "Приятной игры :)".into();
        self.until = Some(Instant::now() + Duration::from_secs(2));
    }
    fn job(&mut self, msg: &str, f: impl FnOnce() -> Result<Event, String> + Send + 'static) {
        if self.task.is_some() {
            return;
        }
        self.status = msg.into();
        let (tx, rx) = channel();
        self.task = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(f().unwrap_or_else(Event::Error));
        });
    }
    fn scan(&mut self) {
        self.job(
            "Ищу лаунчеры и версии Minecraft",
            || match helper(&["scan"])? {
                n @ 10..=41 => Ok(Event::Found((n - 10) as u8)),
                _ => Err("Не удалось проверить установленные версии".into()),
            },
        );
    }
}
impl Launcher {
    pub(super) fn open_bridge(&mut self) {
        if self.client.is_some() || self.starting_client.is_some() || self.bridge.task.is_some() {
            return;
        }
        let id = self
            .selected_instance()
            .filter(|i| i.java.is_none())
            .map_or(instances::DEFAULT, |i| i.id.as_str())
            .to_owned();
        if self.selected_instance().is_some_and(|i| i.java.is_some()) {
            if let Ok(i) = instances::for_launch_id(instances::DEFAULT) {
                self.select_instance(&i);
            }
        }
        let b = &mut self.bridge;
        b.selected = id;
        b.open = true;
        b.initial = false;
        b.until = None;
        b.scan();
    }
    fn play_latest(&mut self) {
        if available() {
            match self.run_bridge() {
                Ok(()) => self.bridge.open = false,
                Err(e) => self.bridge.status = e,
            }
            return;
        }
        let source = if self.bridge.choices & 8 != 0 {
            "legacy"
        } else {
            "tl"
        };
        self.bridge.job("Подготавливаю Minecraft 26.3", move || {
            if helper(&["prepare", source])? != 0 || !available() {
                return Err("Ошибка подготовки, проверь bridge.log".into());
            }
            Ok(Event::Ready)
        });
    }
    pub(super) fn bridge_tick(&mut self, window: &mut Window) {
        if self.bridge.initial {
            self.open_bridge();
        }
        let msg = self.bridge.task.as_ref().and_then(|r| match r.try_recv() {
            Ok(m) => Some(m),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some(Event::Error("Задача прервана".into()))
            }
            _ => None,
        });
        if let Some(msg) = msg {
            self.bridge.task = None;

            match msg {
                Event::Found(n) => {
                    self.bridge.choices = n;
                    self.bridge.status = if available() || n & 24 != 0 {
                        "Horizon 26.3"
                    } else {
                        "Minecraft 26.3 не найден"
                    }
                    .into();
                }
                Event::Ready => match self.run_bridge() {
                    Ok(()) => self.bridge.open = false,
                    Err(e) => self.bridge.status = e,
                },
                Event::Error(e) => self.bridge.status = e,
            }
            window.request_animation_frame();
        }
        if self.bridge.until.is_some_and(|t| Instant::now() >= t) {
            self.bridge.open = false;
            self.bridge.until = None;
            window.request_animation_frame();
        }
        if self.bridge.task.is_some() || self.bridge.until.is_some() {
            window.request_animation_frame();
        }
    }

    fn run_bridge(&mut self) -> Result<(), String> {
        if self.client.is_some()
            || self.starting_client.is_some()
            || self.pending_build_import.is_some()
        {
            return Err("Дождитесь завершения предыдущего запуска".into());
        }
        let instance = instances::for_launch_id(&self.bridge.selected)?;
        if instance.java.is_some() {
            return Err("Выбери профиль Horizon".into());
        }
        if !horizon_launcher::native_status::bundles_on(&instance.home).is_empty() {
            return Err(
                "Для нативных модов нажмите Build and play в совместимой версии Horizon".into(),
            );
        }
        let mut cmd = portable_command(&instance.home)?;
        self.bridge.waiting = true;
        self.client_vars = instance.vars(cmd.get_program());
        let vars = self.client_vars.clone();
        let launch = instance.launch.clone();
        let id = instance.id.clone();
        self.client_error = None;
        self.crash = None;
        self.client_stop_pressed = false;
        self.prepare_log.clear();
        self.client_build = None;
        self.starting_client = Some("Bridge 26.3".into());
        self.starting_instance = Some(id.clone());
        self.starting_pack = None;
        let stop = self.pre_launch_stop_for(&launch);
        cmd.env("HORIZON_TELEMETRY_URL", "off");
        jar_launch::client(
            cmd,
            move |cmd| {
                instances::apply(cmd, &instance)?;
                cmd.envs(vars.iter().map(|(k, v)| (k, v)));
                Ok(())
            },
            launch,
            stop,
            Some(id),
            self.tx.clone(),
        );
        Ok(())
    }
    pub(super) fn bridge_dialog(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        use crate::glass_ui as ui;
        use horizon_theme::glass::{ink, radius};
        let t = self.theme;
        let b = &self.bridge;
        let text = |s: String| ui::text(14., FontWeight::NORMAL, ink::BODY).child(s);
        let mut card = ui::dialog_plate(radius::MODAL)
            .id("bridge-card")
            .occlude()
            .flex()
            .flex_col()
            .w(px(560.))
            .max_w_full()
            .p(px(24.))
            .gap(px(10.))
            .child(ui::text(13., FontWeight::MEDIUM, ink::QUIET).child("HORIZON BRIDGE"))
            .child(ui::text(21., FontWeight::SEMIBOLD, ink::FULL).child(b.status.clone()));

        if b.task.is_none() && b.until.is_none() {
            if available() || b.choices & 24 != 0 {
                card = card
                    .child(text("Minecraft на Rust  /  Одиночная игра".into()))
                    .child(
                        ui::button("bridge-go".into(), "Играть".into(), Kind::Primary, &t)
                            .h(px(44.))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.play_latest();
                                cx.notify();
                            })),
                    );
            } else {
                card = card
                    .child(text(
                        "Установи Minecraft Java 26.3 и нажми «Обновить»".into(),
                    ))
                    .child(
                        ui::button("site".into(), "Horizon".into(), Kind::Primary, &t)
                            .on_click(|_, _, cx| cx.open_url("https://playhorizon.dev/")),
                    )
                    .child(ui::quiet("scan", "Обновить", 36., &t).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            this.bridge.scan();
                            cx.notify();
                        },
                    )));
            }
            card = card.child(
                ui::quiet("close-bridge", "В меню", 34., &t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.bridge.open = false;
                        cx.notify();
                    },
                )),
            );
        }
        div()
            .id("bridge-overlay")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .occlude()
            .child(ui::scrim_backdrop())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(ui::scrim()),
            )
            .child(card)
    }
}
pub(super) fn check() -> Result<(), String> {
    let i = instances::for_launch_id(instances::DEFAULT)?;
    let mut cmd = portable_command(&i.home)?;
    instances::apply(&mut cmd, &i)?;
    horizon_launcher::jars::prepare_launch(
        &mut cmd,
        &i.launch,
        horizon_launcher::jars::Permission::Refuse,
    )
    .map_err(|e| e.to_string())?;
    cmd.env("HORIZON_NO_AUDIO", "1")
        .env("HORIZON_TELEMETRY_URL", "off")
        .args(["--offscreen", "--frames", "4", "--smoke-report"])
        .arg(i.home.join("report.json"));
    let status = cmd.status().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(status.to_string());
    }
    Ok(())
}
fn portable_command(home: &std::path::Path) -> Result<std::process::Command, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let root = exe.parent().unwrap();
    let res = resources();
    if !res.join("horizon-resources.json").is_file() {
        return Err("Нужны ресурсы Horizon 26.3 в папке resources".into());
    }
    std::fs::create_dir_all(home.join("horizon-mods")).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(root.join("engine/Horizon Bridge.exe"));
    cmd.current_dir(home)
        .env("HORIZON_HOME", home)
        .env_remove("HORIZON_SESSION_FILE")
        .env_remove("HORIZON_PLAYER_NAME")
        .env_remove("HORIZON_ACCOUNT_SESSIONS")
        .args([
            "--developer-single-player",
            "--name",
            "Player",
            "--resources",
        ])
        .arg(res)
        .arg("--game-dir")
        .arg(home)
        .arg("--home")
        .arg(home);
    Ok(cmd)
}
