//! Montagem e execução dos argumentos JVM a partir do version.json oficial, incluindo modo offline.
use serde_json::Value;
use std::{fs,path::PathBuf,process::{Child,Command,Stdio}};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Clone,Debug)]
pub struct PlayerAuth { pub username:String, pub uuid:String, pub access_token:String }

fn game_root()->Result<PathBuf,String>{Ok(PathBuf::from(std::env::var_os("APPDATA").ok_or("APPDATA não encontrado.")?).join(".minecraft"))}
fn safe(s:&str)->bool{!s.is_empty()&&s.chars().all(|c|c.is_ascii_alphanumeric()||matches!(c,'.'|'_'|'-'))}
fn allowed_rules(value:&Value)->bool{
 let Some(rules)=value.as_array() else{return true};let mut allowed=false;
 for rule in rules{let action=rule["action"].as_str().unwrap_or("disallow");let os=&rule["os"];
 let name=os["name"].as_str();let arch=os["arch"].as_str();
 if name.map(|n|n=="windows").unwrap_or(true)&&arch.map(|a|a=="x86_64").unwrap_or(true){allowed=action=="allow";}}
 allowed
}
fn arg_strings(value:&Value)->Vec<String>{
 let Some(items)=value.as_array() else{return Vec::new()};let mut out=Vec::new();
 for item in items{
  if item.is_string(){out.push(item.as_str().unwrap_or_default().to_string());}
  else if allowed_rules(&item["rules"]){
   if let Some(s)=item["value"].as_str(){out.push(s.to_string())}
   else if let Some(a)=item["value"].as_array(){out.extend(a.iter().filter_map(Value::as_str).map(str::to_string))}
  }
 }out
}
fn replace_tokens(s:&str, values:&[(&str,String)])->String{
 let mut out=s.to_string();for (key,value) in values{out=out.replace(key,value);}out
}
/// Constrói o processo Java para um perfil local/offline.
pub fn build_java_command(version_id:&str,auth:&PlayerAuth,ram_gb:u32)->Result<Command,String>{
 if !safe(version_id)||!safe(&auth.username)||!safe(&auth.uuid){return Err("Versão ou perfil contém caracteres inválidos.".into())}
 let root=game_root()?;let version_dir=root.join("versions").join(version_id);
 let meta:Value=serde_json::from_slice(&fs::read(version_dir.join(format!("{version_id}.json"))).map_err(|_|"Versão ainda não instalada.")?).map_err(|e|e.to_string())?;
 let main=meta["mainClass"].as_str().ok_or("Manifesto sem mainClass.")?;
 let natives=version_dir.join("natives");
 if !natives.exists(){return Err("Natives não instaladas; instala bibliotecas/assets primeiro.".into())}
 let mut classpath=Vec::new();
 if let Some(libs)=meta["libraries"].as_array(){for lib in libs{
  if !allowed_rules(&lib["rules"]){continue}
  if let Some(path)=lib.pointer("/downloads/artifact/path").and_then(Value::as_str){
   classpath.push(root.join("libraries").join(path));
  }
 }}
 classpath.push(version_dir.join(format!("{version_id}.jar")));
 let classpath=classpath.iter().map(|p|p.to_string_lossy().to_string()).collect::<Vec<_>>().join(";");
 // Versões antigas podem não declarar assetIndex; nesses casos não bloqueamos
 // o arranque por exigir um ficheiro que o manifesto nunca forneceu.
 let assets_id=meta["assetIndex"]["id"].as_str().unwrap_or(version_id);
 let asset_index=root.join("assets").join("indexes").join(format!("{assets_id}.json"));
 if meta.get("assetIndex").is_some() && !asset_index.exists(){
  return Err("Índice de assets em falta. Carrega em INSTALAR VERSÃO JAVA COMPLETA.".into())
 }
 let values=vec![
  ("${auth_player_name}",auth.username.clone()),("${auth_uuid}",auth.uuid.clone()),
  ("${auth_access_token}",auth.access_token.clone()),("${auth_session}",auth.access_token.clone()),
  ("${auth_xuid}",String::new()),("${clientid}",String::new()),
  ("${user_type}","legacy".into()),("${version_name}",version_id.into()),
  ("${version_type}",meta["type"].as_str().unwrap_or("release").into()),
  ("${game_directory}",root.to_string_lossy().to_string()),
  ("${assets_root}",root.join("assets").to_string_lossy().to_string()),
  ("${assets_index_name}",assets_id.into()),("${authlib_injector}",String::new()),
  ("${natives_directory}",natives.to_string_lossy().to_string()),
  ("${library_directory}",root.join("libraries").to_string_lossy().to_string()),
  ("${classpath}",classpath.clone()),("${classpath_separator}",";".into()),
  ("${launcher_name}","GojoLauncher".into()),("${launcher_version}","0.8".into()),
  ("${resolution_width}","854".into()),("${resolution_height}","480".into()),
 ];
 let mut cmd=Command::new("java");
 #[cfg(target_os = "windows")]
 cmd.creation_flags(0x08000000);
 cmd.arg(format!("-Xmx{}G",ram_gb.clamp(1,8))).arg(format!("-Djava.library.path={}",natives.display()));
 let jvm=arg_strings(&meta["arguments"]["jvm"]);
 for arg in jvm{cmd.arg(replace_tokens(&arg,&values));}
 cmd.arg("-cp").arg(classpath).arg(main);
 let game=arg_strings(&meta["arguments"]["game"]);
 for arg in game{cmd.arg(replace_tokens(&arg,&values));}
 // Compatibilidade com manifests antigos sem arguments.game.
 if meta["arguments"]["game"].is_null(){
  cmd.args(["--username",&auth.username,"--version",version_id,"--gameDir"])
   .arg(&root).args(["--assetsDir"]).arg(root.join("assets"))
   .args(["--assetIndex",assets_id,"--uuid",&auth.uuid,"--accessToken",&auth.access_token,"--userType","legacy","--versionType","release"]);
 }
 // Não deixar pipes sem consumidor: a JVM pode bloquear quando o buffer encher.
 cmd.current_dir(&root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
 Ok(cmd)
}
pub fn launch_java(version_id:&str,auth:&PlayerAuth,ram_gb:u32)->Result<Child,String>{
 // Instala primeiro o JSON e o client.jar se o utilizador carregar em JOGAR
 // sem ter usado o botão de instalação completa.
 let root=game_root()?;
 let version_dir=root.join("versions").join(version_id);
 let json_path=version_dir.join(format!("{version_id}.json"));
 let jar_path=version_dir.join(format!("{version_id}.jar"));
 if !json_path.is_file() || !jar_path.is_file() {
  crate::version_manager::install_client_version(version_id)?;
 }
 // Só depois do JSON existir é que podemos resolver bibliotecas, natives e assets.
 crate::library_assets::install_libraries_and_assets(version_id)?;
 build_java_command(version_id,auth,ram_gb)?.spawn().map_err(|e|format!("Não consegui iniciar Java. Confirma o Java 21: {e}"))
}
