use super::*;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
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
    name: Option<String>,
    feedback: String,
    loading: Option<Instant>,
    stage: u8,
    greeting: bool,
    busy_since: Instant,
    warmers: Vec<Receiver<()>>,
    queued: bool,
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
            name: None,
            feedback: String::new(),
            loading: None,
            stage: 0,
            greeting: true,
            busy_since: Instant::now(),
            warmers: Vec::new(),
            queued: false,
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
    pub(super) fn warm(&mut self, home: PathBuf, old: Vec<String>) {
        let (tx, rx) = channel();
        self.warmers.push(rx);
        std::thread::spawn(move || {
            let _ = warm_mod(home, old);
            let _ = tx.send(());
        });
    }
    pub(super) fn busy(&self) -> bool {
        self.task.is_some() || self.loading.is_some() || self.until.is_some() || self.queued
    }
    pub(super) fn intro(&self) -> bool {
        self.initial
            || self.task.is_some()
            || self.loading.is_some()
            || self.queued
            || (!available() && self.choices & 24 == 0)
    }
    pub(super) fn started(&mut self) {
        self.stage = 1;
        self.status = "Загрузка модов".into();
    }
    pub(super) fn stage_line(&mut self, line: &str) -> bool {
        if self.loading.is_none() {
            return false;
        }
        let (stage, label) = if line.starts_with(perf::GAME_FIRST_FRAME) {
            self.loading = None;
            self.until = self.open.then(|| Instant::now() + Duration::from_secs(2));
            self.status = "Приятной игры :)".into();
            return true;
        } else if line.contains("pipelines ready") || line.contains("acquiring the first frame") {
            (5, "Открываю игру")
        } else if line.contains("renderer:") || line.contains("resources loaded") {
            (4, "Настраиваю графику")
        } else if line.contains("block sprites") || line.contains("load core tables") {
            (3, "Загружаю блоки и предметы")
        } else if line.contains("wasm mods loaded")
            || line.contains("content from")
            || line.contains("ignoring minecraft:")
        {
            (2, "Подготавливаю ресурсы")
        } else {
            return false;
        };
        if stage > self.stage {
            self.stage = stage;
            self.status = label.into();
        }
        false
    }
    pub(super) fn end_loading(&mut self) {
        let shown = self.until.take().is_some();
        if self.loading.take().is_some() || shown {
            self.open = false;
        }
    }
    fn job(&mut self, msg: &str, f: impl FnOnce() -> Result<Event, String> + Send + 'static) {
        if self.task.is_some() {
            return;
        }
        self.busy_since = Instant::now();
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
        if self.bridge.busy() {
            self.bridge.open = true;
            return;
        }
        if self.client.is_some() || self.starting_client.is_some() {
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
                Ok(()) => self.bridge.open = true,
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
        self.bridge
            .warmers
            .retain(|rx| matches!(rx.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)));
        if self.bridge.queued && self.bridge.warmers.is_empty() {
            self.bridge.queued = false;
            if let Err(e) = self.run_bridge() {
                self.bridge.status = e;
                self.bridge.open = true;
            }
        }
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
                        "Одиночная игра в Minecraft 26.3"
                    } else {
                        "Minecraft 26.3 не найден"
                    }
                    .into();
                }
                Event::Ready => match self.run_bridge() {
                    Ok(()) => self.bridge.open = true,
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
    }

    fn run_bridge(&mut self) -> Result<(), String> {
        if self.client.is_some()
            || self.starting_client.is_some()
            || self.pending_build_import.is_some()
        {
            return Err("Дождитесь завершения предыдущего запуска".into());
        }
        if !self.bridge.warmers.is_empty() {
            self.bridge.queued = true;
            self.bridge.busy_since = Instant::now();
            self.bridge.status = "Компилирую новые моды".into();
            return Ok(());
        }
        let instance = instances::for_launch_id(&self.bridge.selected)?;
        if instance.java.is_some() {
            return Err("Выбери профиль Horizon".into());
        }
        let mut cmd = portable_command(&instance.home)?;
        self.bridge.waiting = true;
        self.bridge.greeting = false;
        self.bridge.loading = Some(Instant::now());
        self.bridge.stage = 0;
        self.bridge.status = "Проверяю файлы игры".into();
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
                if !horizon_launcher::native_status::bundles_on(&instance.home).is_empty() {
                    return Err(
                        "Для нативных модов нажмите Build and play в совместимой версии Horizon"
                            .into(),
                    );
                }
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
            .child(
                ui::text(13., FontWeight::MEDIUM, ink::QUIET).child("HORIZON BRIDGE   /   v1.0.2"),
            )
            .child(ui::text(21., FontWeight::SEMIBOLD, ink::FULL).child(b.status.clone()));

        if b.loading.is_some() || b.task.is_some() || b.queued {
            let seconds = b.loading.unwrap_or(b.busy_since).elapsed().as_secs();
            let phase = if b.loading.is_some() {
                (b.stage as f32 + 1.) / 6.
            } else {
                0.5 + 0.35 * (b.busy_since.elapsed().as_secs_f32() * 2.).sin()
            };
            card = card
                .child(ui::bar(phase, ui::look().accent_soft))
                .child(text(format!(
                    "Прошло {} мин {} с",
                    seconds / 60,
                    seconds % 60
                )));
            if b.queued || (b.loading.is_some() && b.stage == 1) {
                card = card.child(text(
                    "Первая загрузка новых модов может занять несколько минут"
                        .into(),
                ));
            }
            card = card.child(ui::quiet("bridge-background", "В меню", 34., &t).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.bridge.open = false;
                    cx.notify();
                }),
            ));
        } else if b.until.is_none() {
            if b.greeting {
                card = card
                    .child(ui::text(17., FontWeight::SEMIBOLD, ink::FULL).child("Привет, это обновление Horizon Bridge"))
                    .child(text("Horizon Bridge не просит паролей и других данных аккаунта".into()))
                    .child(text("Исходники выложил на GitHub, ссылки внизу".into()))
                    .child(text("Приятной игры :)".into()));
            }
            if available() || b.choices & 24 != 0 {
                card = card.child(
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
            if b.greeting {
                card = card.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(ui::quiet("bridge-source", "GitHub", 32., &t).on_click(
                            |_, _, cx| cx.open_url("https://github.com/LinkSyne/horizon-bridge"),
                        ))
                        .child(
                            ui::quiet("bridge-releases", "Обновления", 32., &t).on_click(
                                |_, _, cx| {
                                    cx.open_url(
                                        "https://github.com/LinkSyne/horizon-bridge/releases",
                                    )
                                },
                            ),
                        ),
                );
            }
            card = card.child(
                ui::quiet("close-bridge", "В меню", 34., &t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.bridge.open = false;
                        this.bridge.greeting = false;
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
            &nickname(),
            "--resources",
        ])
        .arg(res)
        .arg("--game-dir")
        .arg(home)
        .arg("--home")
        .arg(home);
    Ok(cmd)
}

fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.chars().count())
        && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

fn nickname() -> String {
    std::fs::read_to_string(data().join("nickname.txt"))
        .ok()
        .filter(|s| valid_name(s))
        .unwrap_or_else(|| "Player".into())
}

impl Launcher {
    pub(super) fn save_bridge_name(&mut self) {
        let name = self
            .servers
            .value(servers_page::Field::BridgeName)
            .trim()
            .to_owned();
        self.bridge.feedback = if !valid_name(&name) {
            "Введи от 1 до 16 букв, цифр или знаков _".into()
        } else if std::fs::create_dir_all(data())
            .and_then(|_| std::fs::write(data().join("nickname.txt"), &name))
            .is_err()
        {
            "Не удалось сохранить ник".into()
        } else {
            self.bridge.name = Some(name.clone());
            format!("Ник сохранён ({name})")
        };
    }

    pub(super) fn bridge_account(&mut self, cx: &mut Context<Self>) -> Div {
        use crate::glass_ui as ui;
        use horizon_theme::glass::ink;
        let field = servers_page::Field::BridgeName;
        if self.bridge.name.is_none() {
            let name = nickname();
            self.servers.text(field).set(name.clone());
            self.bridge.name = Some(name);
        }
        let t = self.theme;
        let editor = self.field(field, "Ник", 212., cx);
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(16.))
            .child(ui::text(16., FontWeight::SEMIBOLD, ink::FULL).child("Ник в одиночной игре"))
            .child(
                div().flex().items_center().gap(px(8.)).child(editor).child(
                    ui::button(
                        "bridge-save-name".into(),
                        "Сохранить".into(),
                        Kind::Primary,
                        &t,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.save_bridge_name();
                        cx.notify();
                    })),
                ),
            )
            .child(
                ui::text(13., FontWeight::NORMAL, ink::BODY)
                    .child("Новый ник появится при следующем запуске игры"),
            )
            .child(ui::text(13., FontWeight::NORMAL, ink::FULL).child(self.bridge.feedback.clone()))
    }
}

fn warm_mod(home: PathBuf, previous: Vec<String>) -> Option<()> {
    use sha2::{Digest, Sha256};
    use std::io::{BufRead, BufReader};
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    let list = horizon_launcher::browser::installed::Installed::load(&home).ok()?;
    let scratch = tempfile::tempdir().ok()?;
    let mods = scratch.path().join("horizon-mods");
    std::fs::create_dir(&mods).ok()?;
    let mut count = 0;
    for e in list.entries {
        if e.verdict.as_deref() != Some("Verified") || previous.contains(&e.checksum) {
            continue;
        }
        let file = std::path::Path::new(&e.file);
        if file.parent() != Some(std::path::Path::new("horizon-mods"))
            || file.extension().and_then(|x| x.to_str()) != Some("hmod")
        {
            continue;
        }
        let input = home.join(file);
        if std::fs::metadata(&input).ok()?.len() > 128 * 1024 * 1024 {
            continue;
        }
        let bytes = std::fs::read(input).ok()?;
        if format!("SHA-256:{:x}", Sha256::digest(&bytes)) != e.checksum {
            continue;
        }
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).ok()?;
        if archive.by_name("mod.wasm").is_err() {
            continue;
        }
        std::fs::write(mods.join(file.file_name()?), &bytes).ok()?;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let mut cmd = portable_command(scratch.path()).ok()?;
    let mut child = cmd
        .args(["--offscreen", "--frames", "1"])
        .env("HORIZON_NO_AUDIO", "1")
        .env("HORIZON_TELEMETRY_URL", "off")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(0x08000000 | 0x00004000)
        .spawn()
        .ok()?;
    let (tx, rx) = channel();
    let pipe = child.stderr.take()?;
    std::thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            if line.contains("wasm mods loaded") {
                let _ = tx.send(());
                break;
            }
        }
    });
    let compiled = rx.recv_timeout(Duration::from_secs(180)).is_ok();
    let _ = child.kill();
    let _ = child.wait();
    if !compiled {
        return None;
    }
    let cache = home.join(".horizon-cache/wasm");
    std::fs::create_dir_all(&cache).ok()?;
    for item in std::fs::read_dir(scratch.path().join(".horizon-cache/wasm"))
        .ok()?
        .flatten()
    {
        let path = item.path();
        if !item.file_type().ok()?.is_file()
            || path.extension().and_then(|ext| ext.to_str()) != Some("cwasm")
        {
            continue;
        }
        let dest = cache.join(item.file_name());
        if !dest.exists() {
            let mut tmp = tempfile::NamedTempFile::new_in(&cache).ok()?;
            std::io::copy(&mut std::fs::File::open(path).ok()?, &mut tmp).ok()?;
            let _ = tmp.persist_noclobber(dest);
        }
    }
    Some(())
}

#[cfg(test)]
mod bridge_tests {
    use super::*;

    #[test]
    fn nickname_rules() {
        assert!(valid_name("LinkSyne_42"));
        assert!(valid_name("Игрок"));
        for invalid in ["", "-arg", "a b", "01234567890123456", "name\n"] {
            assert!(!valid_name(invalid));
        }
    }

    #[test]
    fn wait_for_first_frame() {
        let mut b = Bridge::default();
        b.loading = Some(Instant::now());
        b.started();
        assert!(b.until.is_none());
        assert!(!b.stage_line("Horizon: wasm mods loaded (1)"));
        assert_eq!(b.stage, 2);
        assert!(!b.stage_line("Horizon renderer: pipelines ready"));
        assert!(!b.stage_line("Horizon: content from 1 mod(s)"));
        assert_eq!(b.stage, 5);
        assert!(b.stage_line("Horizon: first frame after 3000 ms"));
        assert!(b.loading.is_none());
        assert!(b.until.is_some());
        b.end_loading();
        assert!(!b.open);
    }
}
