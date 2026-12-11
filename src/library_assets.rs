//! Instala bibliotecas, natives Windows e assets a partir do version.json Mojang.
use reqwest::blocking::Client;
use serde_json::Value;
use sha1::{Digest,Sha1};
use std::{fs,io::{Read,Write},path::{Component,Path,PathBuf},time::Duration};
use zip::ZipArchive;

fn client()->Result<Client,String>{Client::builder().user_agent("GojoLauncher/0.8").timeout(Duration::from_secs(240)).build().map_err(|e|e.to_string())}
fn root()->Result<PathBuf,String>{Ok(PathBuf::from(std::env::var_os("APPDATA").ok_or("APPDATA não encontrado.")?).join(".minecraft"))}
fn download(c:&Client,url:&str,path:&Path,expected:Option<&str>,expected_size:Option<u64>)->Result<(),String>{
 if path.is_file(){
  if let Some(size)=expected_size {
   if fs::metadata(path).map(|m|m.len()==size).unwrap_or(false){return Ok(())}
  }
  if let Some(hash)=expected{let b=fs::read(path).map_err(|e|e.to_string())?;if format!("{:x}",Sha1::digest(&b)).eq_ignore_ascii_case(hash){return Ok(())}}
  else if expected_size.is_none(){return Ok(())}
 }
 let bytes=c.get(url).send().map_err(|e|format!("Download falhou: {e}"))?.error_for_status().map_err(|e|e.to_string())?.bytes().map_err(|e|e.to_string())?;
 if let Some(hash)=expected{if !format!("{:x}",Sha1::digest(&bytes)).eq_ignore_ascii_case(hash){return Err(format!("Hash SHA-1 inválido para {}",path.display()))}}
 let parent=path.parent().ok_or("Destino inválido.")?;fs::create_dir_all(parent).map_err(|e|e.to_string())?;
 let tmp=path.with_extension("gojo-tmp");let mut f=fs::File::create(&tmp).map_err(|e|e.to_string())?;f.write_all(&bytes).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;if path.exists(){fs::remove_file(path).map_err(|e|format!("Não consegui substituir ficheiro antigo: {e}"))?;}fs::rename(tmp,path).map_err(|e|e.to_string())
}
fn safe_rel(s:&str)->Result<PathBuf,String>{let p=Path::new(s);if p.components().any(|c|!matches!(c,Component::Normal(_))){return Err("Caminho inseguro no manifesto.".into())}Ok(p.to_path_buf())}
fn allowed(rule:&Value)->bool{
 let rules=match rule.as_array(){Some(v)=>v,None=>return true};let mut allow=false;
 for r in rules{
  let action=r.get("action").and_then(Value::as_str).unwrap_or("disallow");
  let os=r.get("os");let name=os.and_then(|v|v.get("name")).and_then(Value::as_str);let arch=os.and_then(|v|v.get("arch")).and_then(Value::as_str);
  let requires_unsupported_feature=r.get("features").and_then(Value::as_object)
   .map(|features|features.values().any(|v|v.as_bool()==Some(true))).unwrap_or(false);
  let matches=!requires_unsupported_feature&&name.map(|n|n=="windows").unwrap_or(true)&&arch.map(|a|a=="x86_64").unwrap_or(true);
  if matches{allow=action=="allow";}
 }
 allow
}
fn extract_natives(jar:&Path,dest:&Path)->Result<(),String>{
 let file=fs::File::open(jar).map_err(|e|e.to_string())?;let mut archive=ZipArchive::new(file).map_err(|e|format!("Native ZIP inválido: {e}"))?;
 for i in 0..archive.len(){let mut entry=archive.by_index(i).map_err(|e|e.to_string())?;if entry.is_dir(){continue}let name=entry.name().to_string();if name.starts_with("META-INF/"){continue}
 let rel=safe_rel(&name)?;let out=dest.join(rel);if let Some(parent)=out.parent(){fs::create_dir_all(parent).map_err(|e|e.to_string())?}
 let mut bytes=Vec::new();entry.read_to_end(&mut bytes).map_err(|e|e.to_string())?;fs::write(out,bytes).map_err(|e|e.to_string())?;
 }Ok(())
}
fn maven_artifact_path(coordinate:&str)->Option<PathBuf>{
 let (parts,extension)=coordinate.split_once('@').unwrap_or((coordinate,"jar"));
 let fields=parts.split(':').collect::<Vec<_>>();
 if fields.len()<3||fields.len()>4||fields.iter().any(|v|v.is_empty()||v.contains('/')||v.contains('\\')){return None}
 let group=fields[0].replace('.',"/");let artifact=fields[1];let version=fields[2];
 let classifier=fields.get(3).map(|v|format!("-{v}")).unwrap_or_default();
 Some(PathBuf::from(format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.{extension}")))
}
/// Instala todos os artefactos de bibliotecas compatíveis com Windows x64 e os assets.
pub fn install_libraries_and_assets(version_id:&str)->Result<String,String>{
 if version_id.is_empty()||!version_id.chars().all(|c|c.is_ascii_alphanumeric()||matches!(c,'.'|'_'|'-')){return Err("Versão inválida.".into())}
 let c=client()?;let root=root()?;
 let (version,_base_version_id)=crate::java_launcher::resolved_version_metadata(version_id)?;
 let libs=version.get("libraries").and_then(Value::as_array);let mut count=0usize;
 let natives_dir=root.join("versions").join(version_id).join("natives");
 fs::create_dir_all(&natives_dir).map_err(|e|format!("Não consegui criar a pasta natives: {e}"))?;
 if let Some(libs)=libs { for lib in libs{
  if !allowed(&lib["rules"]){continue}
  if let Some(artifact)=lib.pointer("/downloads/artifact"){
   if let (Some(url),Some(rel))=(artifact["url"].as_str(),artifact["path"].as_str()){
    let path=root.join("libraries").join(safe_rel(rel)?);download(&c,url,&path,artifact["sha1"].as_str(),artifact["size"].as_u64())?;count+=1;
   }
  }else if let Some(name)=lib["name"].as_str(){
   if let Some(rel)=maven_artifact_path(name){
    let rel=safe_rel(rel.to_str().unwrap_or_default())?;
    let path=root.join("libraries").join(&rel);
    let base=lib["url"].as_str().unwrap_or("https://libraries.minecraft.net/");
    let url=format!("{}/{}",base.trim_end_matches('/'),rel.to_string_lossy());
    download(&c,&url,&path,None,None)?;count+=1;
   }
  }
  if let Some(classifiers)=lib.pointer("/downloads/classifiers"){
   let native_key=lib.pointer("/natives/windows").and_then(Value::as_str).map(|s|s.replace("${arch}","64"));
   if let Some(key)=native_key{if let Some(n)=classifiers.get(&key){if let (Some(url),Some(rel))=(n["url"].as_str(),n["path"].as_str()){
    let path=root.join("libraries").join(safe_rel(rel)?);download(&c,url,&path,n["sha1"].as_str(),n["size"].as_u64())?;
    let cache_key=n["sha1"].as_str().filter(|v|!v.is_empty()).unwrap_or(rel).replace(|c:char|!c.is_ascii_alphanumeric(),"_");
    let marker=natives_dir.join(format!(".gojo-native-{cache_key}.ok"));
    if !marker.is_file(){
     extract_natives(&path,&natives_dir)?;
     fs::write(&marker,b"ok").map_err(|e|format!("Não consegui guardar cache das natives: {e}"))?;
    }
    count+=1;
   }}}
  }
 }}
 let Some(index)=version.get("assetIndex") else {
  return Ok(format!("{count} ficheiros de bibliotecas instalados; esta versão histórica não possui assetIndex."));
 };
 let asset_id=index["id"].as_str().ok_or("ID de assets inválido.")?;let index_url=index["url"].as_str().ok_or("URL do índice de assets inválida.")?;
 let index_path=root.join("assets").join("indexes").join(format!("{asset_id}.json"));download(&c,index_url,&index_path,index["sha1"].as_str(),index["size"].as_u64())?;
 let asset_json:Value=serde_json::from_slice(&fs::read(&index_path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 let objects=asset_json["objects"].as_object().ok_or("Índice de assets inválido.")?;
 for obj in objects.values(){let hash=obj["hash"].as_str().ok_or("Asset sem hash.")?;if hash.len()<2{return Err("Hash de asset inválido.".into())}
 let url=format!("https://resources.download.minecraft.net/{}/{}", &hash[..2],hash);let path=root.join("assets").join("objects").join(&hash[..2]).join(hash);
 download(&c,&url,&path,Some(hash),obj["size"].as_u64())?;count+=1;
 }
 Ok(format!("{count} ficheiros de bibliotecas/assets instalados; natives em {}",natives_dir.display()))
}
