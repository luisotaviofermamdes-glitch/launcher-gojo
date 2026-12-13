//! Montagem e execução dos argumentos JVM a partir do version.json oficial, incluindo modo offline.
use serde_json::Value;
use std::{fs,io,path::{Path,PathBuf},process::{Child,Command,Stdio},time::Duration};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Clone,Debug)]
pub struct PlayerAuth { pub username:String, pub uuid:String, pub access_token:String }

/// Cria uma identidade offline compatível com o UUID usado pelo Minecraft Java.
/// Não contacta Microsoft/Mojang nem simula autenticação premium.
pub fn create_offline_player(username: &str) -> Result<PlayerAuth, String> {
    let username = username.trim();
    if !(3..=16).contains(&username.len())
        || !username.is_ascii()
        || !username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("Nickname inválido: usa 3 a 16 letras, números ou _.".into());
    }

    // UUID.nameUUIDFromBytes("OfflinePlayer:<name>"): MD5 com bits UUID v3.
    let digest = md5::compute(format!("OfflinePlayer:{username}"));
    let mut bytes = digest.0;
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let uuid = format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32]);

    Ok(PlayerAuth { username: username.to_string(), uuid, access_token: "0".into() })
}

#[cfg(test)]
mod offline_profile_tests {
    use super::*;

    #[test]
    fn offline_uuid_is_stable_and_well_formed() {
        let first = create_offline_player("GojoPlayer").unwrap();
        let second = create_offline_player("GojoPlayer").unwrap();
        assert_eq!(first.uuid, second.uuid);
        assert_eq!(first.uuid.len(), 36);
        assert_eq!(first.username, "GojoPlayer");
    }

    #[test]
    fn rejects_invalid_usernames() {
        assert!(create_offline_player("ab").is_err());
        assert!(create_offline_player("name with spaces").is_err());
        assert!(create_offline_player("nome-com-hifen").is_err());
    }
}

fn game_root()->Result<PathBuf,String>{Ok(PathBuf::from(std::env::var_os("APPDATA").ok_or("APPDATA não encontrado.")?).join(".minecraft"))}
fn safe(s:&str)->bool{!s.is_empty()&&s.chars().all(|c|c.is_ascii_alphanumeric()||matches!(c,'.'|'_'|'-'))}
fn allowed_rules(value:&Value)->bool{
 let Some(rules)=value.as_array() else{return true};let mut allowed=false;
 for rule in rules{
  let action=rule["action"].as_str().unwrap_or("disallow");
  let os=&rule["os"];
  let name=os["name"].as_str();let arch=os["arch"].as_str();
  // Features such as quick-play are not enabled by this offline launcher.
  // A rule requiring one of those features must therefore not be applied.
  let requires_unsupported_feature=rule.get("features").and_then(Value::as_object)
   .map(|features|features.values().any(|v|v.as_bool()==Some(true))).unwrap_or(false);
  if !requires_unsupported_feature && name.map(|n|n=="windows").unwrap_or(true)
   && arch.map(|a|a=="x86_64").unwrap_or(true){allowed=action=="allow";}
 }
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
fn maven_artifact_path(coordinate:&str)->Option<PathBuf>{
 let (parts,extension)=coordinate.split_once('@').unwrap_or((coordinate,"jar"));
 let fields=parts.split(':').collect::<Vec<_>>();
 if fields.len()<3||fields.len()>4||fields.iter().any(|v|v.is_empty()||v.contains('/')||v.contains('\\')){return None}
 let group=fields[0].replace('.',"/");
 let artifact=fields[1];let version=fields[2];
 let classifier=fields.get(3).map(|v|format!("-{v}")).unwrap_or_default();
 Some(PathBuf::from(format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.{extension}")))
}

fn replace_tokens(s:&str, values:&[(&str,String)])->String{
 let mut out=s.to_string();for (key,value) in values{out=out.replace(key,value);}out
}
fn java_major(version_id: &str, meta: &Value) -> u64 {
    if let Some(major) = meta.pointer("/javaVersion/majorVersion").and_then(Value::as_u64) {
        return major;
    }
    if version_id.starts_with("1.17") {
        16
    } else if version_id.starts_with("1.20.5") || version_id.starts_with("1.21") || version_id.starts_with("1.22") {
        21
    } else if version_id.starts_with("1.18") || version_id.starts_with("1.19") || version_id.starts_with("1.20") {
        17
    } else {
        8
    }
}

fn java_version_of(path: &Path) -> Option<u64> {
    let mut command = Command::new(path);
    #[cfg(target_os = "windows")]
    command.creation_flags(0x08000000);
    let output = command.arg("-version").output().ok()?;
    let text = format!("{}{}", String::from_utf8_lossy(&output.stderr), String::from_utf8_lossy(&output.stdout));
    let quoted = text.split('"').nth(1)?;
    let first = quoted.split('.').next()?;
    if first == "1" {
        quoted.split('.').nth(1)?.parse().ok()
    } else {
        first.parse().ok()
    }
}

fn java_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let mut add = |path: PathBuf| {
        if path.is_file() && !candidates.contains(&path) { candidates.push(path); }
    };
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let bin = PathBuf::from(home).join("bin");
        add(bin.join("java.exe"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = Command::new("where.exe").arg("java.exe").creation_flags(0x08000000).output() {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                let java = PathBuf::from(line.trim());
                add(java);
            }
        }
        for variable in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(variable) {
                for folder in ["Eclipse Adoptium", "Java", "Programs/Eclipse Adoptium"] {
                    let root = PathBuf::from(&base).join(folder);
                    if let Ok(entries) = fs::read_dir(root) {
                        for entry in entries.flatten() {
                            let bin = entry.path().join("bin");
                            add(bin.join("java.exe"));
                        }
                    }
                }
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(path) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path) { add(dir.join("java")); }
        }
    }
    candidates
}

#[cfg(target_os = "windows")]
fn install_java_runtime(required: u64) -> Result<PathBuf, String> {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or("APPDATA não encontrado para instalar o Java.")?;
    let runtime_dir = appdata.join("GojoLauncher").join("runtimes").join(format!("java-{required}"));
    if let Ok(entries) = fs::read_dir(&runtime_dir) {
        for entry in entries.flatten() {
            let java = entry.path().join("bin").join("java.exe");
            if java.is_file() { return Ok(java); }
        }
    }

    if runtime_dir.exists() {
        fs::remove_dir_all(&runtime_dir)
            .map_err(|e| format!("Não consegui limpar a instalação incompleta do Java: {e}"))?;
    }
    fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("Não consegui criar a pasta do Java: {e}"))?;

    let archive_path = runtime_dir.with_file_name(format!("java-{required}.zip"));
    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{required}/ga/windows/x64/jre/hotspot/normal/eclipse"
    );
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| format!("Não consegui preparar o download do Java: {e}"))?;
    let mut response = client.get(url).send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Não consegui transferir o Java {required}: {e}"))?;
    let mut archive_file = fs::File::create(&archive_path)
        .map_err(|e| format!("Não consegui guardar o instalador do Java: {e}"))?;
    io::copy(&mut response, &mut archive_file)
        .map_err(|e| format!("O download do Java ficou incompleto: {e}"))?;
    drop(archive_file);

    let archive_file = fs::File::open(&archive_path)
        .map_err(|e| format!("Não consegui abrir o pacote do Java: {e}"))?;
    let mut archive = zip::ZipArchive::new(archive_file)
        .map_err(|e| format!("O pacote do Java está inválido: {e}"))?;
    archive.extract(&runtime_dir)
        .map_err(|e| format!("Não consegui extrair o Java: {e}"))?;
    let _ = fs::remove_file(&archive_path);

    for entry in fs::read_dir(&runtime_dir).map_err(|e| e.to_string())?.flatten() {
        let java = entry.path().join("bin").join("java.exe");
        if java.is_file() { return Ok(java); }
    }
    Err(format!("O Java {required} foi transferido, mas não encontrei java.exe na instalação."))
}

#[cfg(not(target_os = "windows"))]
fn install_java_runtime(required: u64) -> Result<PathBuf, String> {
    Err(format!("Esta versão precisa do Java {required}. A instalação automática está disponível no Windows."))
}

fn find_java(version_id: &str, meta: &Value) -> Result<PathBuf, String> {
    let required = java_major(version_id, meta);
    // Primeiro verifica o runtime privado do Gojo; evita pesquisar todas as pastas do Windows.
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let runtime_dir = PathBuf::from(appdata).join("GojoLauncher").join("runtimes").join(format!("java-{required}"));
        if let Ok(entries) = fs::read_dir(runtime_dir) {
            for entry in entries.flatten() {
                let java = entry.path().join("bin").join("java.exe");
                if java.is_file() && java_version_of(&java) == Some(required) {
                    return Ok(java);
                }
            }
        }
    }
    for candidate in java_candidates() {
        if java_version_of(&candidate) == Some(required) { return Ok(candidate); }
    }
    install_java_runtime(required)
}

/// Constrói o processo Java para um perfil local/offline.
/// Resolve a herança dos perfis Fabric/Forge/NeoForge/Quilt sobre a versão vanilla.
pub fn resolved_version_metadata(version_id:&str)->Result<(Value,String),String>{
 if !safe(version_id){return Err("Perfil contém caracteres inválidos.".into())}
 let root=game_root()?;
 let child_path=root.join("versions").join(version_id).join(format!("{version_id}.json"));
 let child:Value=serde_json::from_slice(&fs::read(&child_path).map_err(|_|"Versão ainda não instalada.")?).map_err(|e|e.to_string())?;
 let Some(parent_id)=child["inheritsFrom"].as_str() else{return Ok((child,version_id.to_string()))};
 if !safe(parent_id){return Err("Versão base do perfil inválida.".into())}
 let parent_path=root.join("versions").join(parent_id).join(format!("{parent_id}.json"));
 let parent:Value=serde_json::from_slice(&fs::read(&parent_path).map_err(|_|format!("A versão base {parent_id} não está instalada."))?).map_err(|e|e.to_string())?;
 let mut merged=parent;
 if let (Some(dst),Some(src))=(merged.as_object_mut(),child.as_object()){
  for (key,value) in src{
   if key=="libraries"{
    let mut libs=dst.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    libs.extend(value.as_array().cloned().unwrap_or_default());
    dst.insert(key.clone(),Value::Array(libs));
   }else if key=="arguments"{
    let mut args=dst.get(key).and_then(Value::as_object).cloned().unwrap_or_default();
    if let Some(child_args)=value.as_object(){
     for (arg_key,arg_value) in child_args{
      if arg_key=="jvm"{
       let mut combined=args.get(arg_key).and_then(Value::as_array).cloned().unwrap_or_default();
       combined.extend(arg_value.as_array().cloned().unwrap_or_default());
       args.insert(arg_key.clone(),Value::Array(combined));
      }else{args.insert(arg_key.clone(),arg_value.clone());}
     }
    }
    dst.insert(key.clone(),Value::Object(args));
   }else{dst.insert(key.clone(),value.clone());}
  }
 }
 Ok((merged,parent_id.to_string()))
}

pub fn build_java_command(version_id:&str,auth:&PlayerAuth,ram_gb:u32)->Result<Command,String>{
 if !safe(version_id)||!safe(&auth.username)||!safe(&auth.uuid){return Err("Versão ou perfil contém caracteres inválidos.".into())}
 let root=game_root()?;let version_dir=root.join("versions").join(version_id);
 let (meta,base_version_id)=resolved_version_metadata(version_id)?;
 let main=meta["mainClass"].as_str().ok_or("Manifesto sem mainClass.")?;
 let java=find_java(version_id,&meta)?;
 let natives=version_dir.join("natives");
 if !natives.exists(){return Err("Natives não instaladas; instala bibliotecas/assets primeiro.".into())}
 let mut classpath=Vec::new();
 if let Some(libs)=meta["libraries"].as_array(){for lib in libs{
  if !allowed_rules(&lib["rules"]){continue}
  if let Some(path)=lib.pointer("/downloads/artifact/path").and_then(Value::as_str){
   classpath.push(root.join("libraries").join(path));
  }else if let Some(name)=lib["name"].as_str(){
   if let Some(path)=maven_artifact_path(name){
    classpath.push(root.join("libraries").join(path));
   }
  }
 }}
 classpath.push(root.join("versions").join(&base_version_id).join(format!("{base_version_id}.jar")));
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
 let mut cmd=Command::new(java);
 #[cfg(target_os = "windows")]
 cmd.creation_flags(0x08000000);
 // G1GC costuma oferecer pausas mais estáveis sem consumir memória excessiva em portáteis.
 cmd.args(["-Xms512M"])
  .arg(format!("-Xmx{}G",ram_gb.clamp(1,8)))
  .args(["-XX:+UseG1GC","-XX:+ParallelRefProcEnabled","-XX:MaxGCPauseMillis=100","-XX:+DisableExplicitGC","-XX:G1ReservePercent=20","-XX:+UseStringDeduplication"])
  .arg(format!("-Djava.library.path={}",natives.display()));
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
 // Guardar o erro do jogo num ficheiro, sem abrir uma janela de terminal.
 let log_dir = std::env::var_os("APPDATA").map(PathBuf::from)
     .ok_or("APPDATA não encontrado.")?.join("GojoLauncher").join("logs");
 fs::create_dir_all(&log_dir).map_err(|e| format!("Não consegui criar a pasta de logs: {e}"))?;
 let log_path = log_dir.join("latest.log");
 let log = fs::File::create(&log_path).map_err(|e| format!("Não consegui criar o log: {e}"))?;
 let error_log = log.try_clone().map_err(|e| e.to_string())?;
 cmd.current_dir(&root).stdin(Stdio::null()).stdout(Stdio::from(log)).stderr(Stdio::from(error_log));
 Ok(cmd)
}
pub fn launch_java(version_id:&str,auth:&PlayerAuth,ram_gb:u32)->Result<Child,String>{
 // Instala primeiro o JSON e o client.jar se o utilizador carregar em JOGAR
 // sem ter usado o botão de instalação completa.
 let root=game_root()?;
 let version_dir=root.join("versions").join(version_id);
 let json_path=version_dir.join(format!("{version_id}.json"));
 if !json_path.is_file(){crate::version_manager::install_client_version(version_id)?;}
 let child:Value=serde_json::from_slice(&fs::read(&json_path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 if let Some(parent_id)=child["inheritsFrom"].as_str(){
  let parent_dir=root.join("versions").join(parent_id);
  if !parent_dir.join(format!("{parent_id}.json")).is_file()||!parent_dir.join(format!("{parent_id}.jar")).is_file(){
   crate::version_manager::install_client_version(parent_id)?;
  }
 }else if !version_dir.join(format!("{version_id}.jar")).is_file(){
  crate::version_manager::install_client_version(version_id)?;
 }
 // Instala bibliotecas do perfil e da versão vanilla herdada.
 crate::library_assets::install_libraries_and_assets(version_id)?;
 build_java_command(version_id,auth,ram_gb)?.spawn().map_err(|e|format!("Não consegui iniciar o Minecraft: {e}. O registo fica em %APPDATA%\\GojoLauncher\\logs\\latest.log"))
}


/// Instala uma versão principal do Java no diretório privado do Gojo.
pub fn install_java_major(major: u64) -> Result<PathBuf, String> {
    if !(8..=27).contains(&major) {
        return Err("Escolhe uma versão Java entre 8 e 27.".into());
    }
    install_java_runtime(major)
}

/// Devolve as versões principais de Java já disponíveis no computador e nos runtimes do Gojo.
pub fn installed_java_majors() -> Vec<u64> {
    let mut majors = Vec::new();
    for candidate in java_candidates() {
        if let Some(major) = java_version_of(&candidate) {
            if !majors.contains(&major) { majors.push(major); }
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let root = PathBuf::from(appdata).join("GojoLauncher").join("runtimes");
        if let Ok(entries) = fs::read_dir(root) {
            for entry in entries.flatten() {
                if let Ok(files) = fs::read_dir(entry.path()) {
                    for file in files.flatten() {
                        let java = file.path().join("bin").join("java.exe");
                        if let Some(major) = java_version_of(&java) {
                            if !majors.contains(&major) { majors.push(major); }
                        }
                    }
                }
            }
        }
    }
    majors.sort_unstable();
    majors
}
