import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.net.URI;
import java.security.MessageDigest;
public final class Bridge {
 static final Path root=Path.of("").toAbsolutePath(), data=Path.of(System.getenv().getOrDefault("BRIDGE_DATA",root.toString())), app=Path.of(System.getenv("APPDATA")),local=Path.of(System.getenv("LOCALAPPDATA"));
 static final Path legacy=app.resolve(".tlauncher/legacy/Minecraft/game"), tl=app.resolve(".minecraft");
 static final String hash="33680f5f2ac32864d6d7cf5e56a705fdb3e05f4c";
 static boolean has(Path base,String version) {
  Path p=base.resolve("versions").resolve(version);
  return Files.isRegularFile(p.resolve(version+".json"))&&Files.isRegularFile(p.resolve(version+".jar"));
 }
 static int scan(){
  int n=0;  if(has(legacy,"26.3"))n|=8;
  if(has(tl,"26.3"))n|=16;
  return n;
 }
 static boolean verified(Path p,String expected)throws Exception{
  if(!Files.isRegularFile(p))return false;
  var md=MessageDigest.getInstance("SHA-1");
  try(var in=Files.newInputStream(p)){byte[] b=new byte[65536];int n;while((n=in.read(b))>0)md.update(b,0,n);}
  return HexFormat.of().formatHex(md.digest()).equals(expected);
 }
 static void prepare(Path game)throws Exception{
  if(!has(game,"26.3"))throw new IOException("Minecraft 26.3 не найден");
  Path dir=Files.createDirectories(data.resolve("preparation")),server=dir.resolve("server.jar");
  if(!verified(server,hash)){
   Path temp=Files.createTempFile(dir,"server",".part");
   try{
    var c=URI.create("https://piston-data.mojang.com/v1/objects/"+hash+"/server.jar").toURL().openConnection();
    c.setConnectTimeout(20000);c.setReadTimeout(60000);
    try(var in=c.getInputStream()){Files.copy(in,temp,StandardCopyOption.REPLACE_EXISTING);}
    if(!verified(temp,hash))throw new IOException("SHA-1");
    Files.move(temp,server,StandardCopyOption.REPLACE_EXISTING);
   }finally{Files.deleteIfExists(temp);}
  }
  Path prep=root.resolve("prepare");
  String meta="11f1aefe473eefba0af62e3286c33b692807b2eb";
  Path manifest=dir.resolve("26.3.json");
  if(!verified(manifest,meta)){
   var c=URI.create("https://piston-meta.mojang.com/v1/packages/"+meta+"/26.3.json").toURL().openConnection();
   c.setConnectTimeout(20000);c.setReadTimeout(60000);
   try(var in=c.getInputStream()){Files.copy(in,manifest,StandardCopyOption.REPLACE_EXISTING);}
   if(!verified(manifest,meta))throw new IOException("Version SHA-1");
  }
  var pb=new ProcessBuilder(prep.resolve("horizon-prepare.exe").toString(),"--root",prep.toString(),"--prepare","--complete","--minecraft-dir",game.toString(),"--java-home",root.resolve("runtime").toString(),"--server-jar",server.toString(),"--output",data.resolve("resources").toString());
  Collections.addAll(pb.command(),"--version-json",manifest.toString());
  pb.environment().put("JAVA_HOME",root.resolve("runtime").toString());
  pb.environment().put("PATH",root.resolve("runtime/bin")+";"+System.getenv("PATH"));
  if(pb.directory(dir.toFile()).inheritIO().start().waitFor()!=0)throw new IOException("horizon-prepare");
 }
 public static void main(String[] args)throws Exception{
  if(args[0].equals("scan"))System.exit(10+scan());
  if(args[0].equals("prepare"))prepare(switch(args[1]){case "legacy"->legacy;case "tl"->tl;default->Path.of(args[1]);});
 }
}


