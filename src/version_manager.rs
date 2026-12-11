//! Download e instalação básica de versões oficiais Java Edition.
//! Obtém o manifesto Mojang, o JSON da versão e o client.jar; valida SHA-1.
use reqwest::blocking::Client;
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::{fs, io::Write, path::{Path, PathBuf}, time::Duration};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Deserialize)]
pub struct VersionManifest { pub versions: Vec<VersionRef> }
#[derive(Debug, Clone, Deserialize)]
pub struct VersionRef {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
}
#[derive(Debug, Deserialize)]
pub struct VersionMetadata {
    pub id: String,
    pub downloads: Downloads,
}
#[derive(Debug, Deserialize)]
pub struct Downloads { pub client: DownloadInfo }
#[derive(Debug, Deserialize)]
pub struct DownloadInfo {
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

fn http() -> Result<Client, String> {
    Client::builder().user_agent("GojoLauncher/0.7").timeout(Duration::from_secs(180))
        .build().map_err(|e| format!("Erro ao criar cliente HTTP: {e}"))
}
fn minecraft_root() -> Result<PathBuf, String> {
    let roaming = std::env::var_os("APPDATA").ok_or("APPDATA não existe neste Windows.")?;
    Ok(PathBuf::from(roaming).join(".minecraft"))
}
fn safe_version_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}
fn fetch_json<T: for<'de> Deserialize<'de>>(client: &Client, url: &str) -> Result<T, String> {
    client.get(url).send().map_err(|e| format!("Falha no download: {e}"))?
        .error_for_status().map_err(|e| format!("Servidor respondeu com erro: {e}"))?
        .json().map_err(|e| format!("JSON recebido é inválido: {e}"))
}
pub fn list_releases() -> Result<Vec<String>, String> {
    let manifest: VersionManifest = fetch_json(&http()?, MANIFEST_URL)?;
    Ok(manifest.versions.into_iter().filter(|v| v.kind == "release").map(|v| v.id).collect())
}
fn sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("Caminho de destino inválido.")?;
    fs::create_dir_all(parent).map_err(|e| format!("Não consegui criar a pasta: {e}"))?;
    let tmp = path.with_extension("download.tmp");
    let mut file = fs::File::create(&tmp).map_err(|e| format!("Não consegui criar ficheiro: {e}"))?;
    file.write_all(bytes).map_err(|e| format!("Falha ao gravar download: {e}"))?;
    file.sync_all().map_err(|e| format!("Falha ao finalizar ficheiro: {e}"))?;
    if path.exists() { fs::remove_file(path).map_err(|e| format!("Não consegui substituir o ficheiro antigo: {e}"))?; }
    fs::rename(&tmp, path).map_err(|e| format!("Falha ao colocar ficheiro no destino: {e}"))
}

/// Instala o manifesto da versão e o client.jar oficial em .minecraft/versions.
/// Bibliotecas e assets são tratados num passo separado do pipeline do launcher.
pub fn install_client_version(version_id: &str) -> Result<PathBuf, String> {
    if !safe_version_id(version_id) { return Err("ID de versão inválido.".into()); }
    let client = http()?;
    let manifest: VersionManifest = fetch_json(&client, MANIFEST_URL)?;
    let entry = manifest.versions.into_iter().find(|v| v.id == version_id)
        .ok_or_else(|| format!("A versão {version_id} não consta no manifesto oficial."))?;
    let metadata: serde_json::Value = fetch_json(&client, &entry.url)?;
    if metadata["id"].as_str() != Some(version_id) { return Err("O manifesto devolveu uma versão diferente da pedida.".into()); }
    let download = &metadata["downloads"]["client"];
    let url = download["url"].as_str().ok_or("URL do client.jar ausente.")?;
    let expected_size = download["size"].as_u64().ok_or("Tamanho do client.jar ausente.")?;
    let expected_sha1 = download["sha1"].as_str().ok_or("SHA-1 do client.jar ausente.")?;
    let root = minecraft_root()?.join("versions").join(version_id);
    let json_path = root.join(format!("{version_id}.json"));
    let jar_path = root.join(format!("{version_id}.jar"));
    // Preserva o version.json integral: libraries, assetIndex, arguments, mainClass, etc.
    let metadata_bytes = serde_json::to_vec_pretty(&metadata).map_err(|e| e.to_string())?;
    write_atomic(&json_path, &metadata_bytes)?;
    let response = client.get(url).send()
        .map_err(|e| format!("Falha ao descarregar o client.jar: {e}"))?
        .error_for_status().map_err(|e| format!("Download do client.jar falhou: {e}"))?;
    let bytes = response.bytes().map_err(|e| format!("Não consegui ler o client.jar: {e}"))?;
    if bytes.len() as u64 != expected_size {
        return Err("O tamanho do client.jar não corresponde ao manifesto Mojang.".into());
    }
    if !sha1_hex(&bytes).eq_ignore_ascii_case(expected_sha1) {
        return Err("A validação SHA-1 do client.jar falhou; ficheiro rejeitado.".into());
    }
    write_atomic(&jar_path, &bytes)?;
    Ok(jar_path)
}
