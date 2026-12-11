//! Instala Fabric, Forge, NeoForge e Quilt através dos instaladores oficiais.
use std::{fs, path::PathBuf, process::Command, time::Duration};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

fn game_root() -> Result<PathBuf, String> {
    Ok(PathBuf::from(std::env::var_os("APPDATA").ok_or("APPDATA não encontrado.")?).join(".minecraft"))
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent("GojoLauncher/0.9 (https://github.com/luisotaviofermamdes-glitch/launcher-gojo)")
        .timeout(Duration::from_secs(600))
        .build().map_err(|e| e.to_string())
}

fn download(client: &reqwest::blocking::Client, url: &str, path: &std::path::Path) -> Result<(), String> {
    let mut response = client.get(url).send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Falha ao transferir instalador: {e}"))?;
    let mut file = fs::File::create(path).map_err(|e| e.to_string())?;
    std::io::copy(&mut response, &mut file).map_err(|e| format!("Download incompleto: {e}"))?;
    Ok(())
}

fn run_installer(java: &std::path::Path, jar: &std::path::Path, args: &[String]) -> Result<(), String> {
    let mut command = Command::new(java);
    #[cfg(target_os = "windows")]
    command.creation_flags(0x08000000);
    let output = command.arg("-jar").arg(jar).args(args).output()
        .map_err(|e| format!("Não consegui executar o instalador: {e}"))?;
    if !output.status.success() {
        let details = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let message = if !details.trim().is_empty() { details } else { stdout };
        return Err(format!("O instalador terminou com erro ({}): {}", output.status, message.chars().take(1200).collect::<String>()));
    }
    Ok(())
}

pub fn install(loader: &str, minecraft_version: &str) -> Result<String, String> {
    if !minecraft_version.starts_with("1.") || !minecraft_version.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err("Versão do Minecraft inválida.".into());
    }
    let root = game_root()?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let installer_dir = std::env::var_os("APPDATA").map(PathBuf::from)
        .ok_or("APPDATA não encontrado.")?.join("GojoLauncher").join("installers");
    fs::create_dir_all(&installer_dir).map_err(|e| e.to_string())?;
    let http = client()?;
    let java = crate::java_launcher::install_java_major(21)?;
    let (url, filename, args) = match loader {
        "fabric" => {
            #[derive(serde::Deserialize)]
            struct InstallerVersion { url: String, version: String, stable: bool }
            let versions: Vec<InstallerVersion> = http.get("https://meta.fabricmc.net/v2/versions/installer")
                .send().and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Não consegui consultar Fabric: {e}"))?
                .json().map_err(|e| format!("Resposta Fabric inválida: {e}"))?;
            let installer = versions.iter().find(|v| v.stable).or_else(|| versions.first())
                .ok_or("Não há instalador Fabric disponível.")?;
            let loader_versions: Vec<serde_json::Value> = http.get(format!("https://meta.fabricmc.net/v2/versions/loader/{minecraft_version}"))
                .send().and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Fabric não suporta Minecraft {minecraft_version}: {e}"))?
                .json().map_err(|e| e.to_string())?;
            let loader_version = loader_versions.first().and_then(|v| v.pointer("/loader/version")).and_then(|v| v.as_str())
                .ok_or("Não encontrei uma versão Fabric compatível com este Minecraft.")?;
            (installer.url.clone(), format!("fabric-installer-{}.jar", installer.version),
             vec!["client".into(), "-dir".into(), root.to_string_lossy().to_string(), "-mcversion".into(), minecraft_version.into(), "-loader".into(), loader_version.into()])
        }
        "forge" => {
            #[derive(serde::Deserialize)]
            struct Promotions { promos: std::collections::HashMap<String, String> }
            let promos: Promotions = http.get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
                .send().and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Não consegui consultar Forge: {e}"))?
                .json().map_err(|e| e.to_string())?;
            let forge_version = promos.promos.get(&format!("{minecraft_version}-recommended"))
                .or_else(|| promos.promos.get(&format!("{minecraft_version}-latest")))
                .ok_or("Não existe uma versão Forge recomendada para esta versão do Minecraft.")?;
            let full = format!("{minecraft_version}-{forge_version}");
            (format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{full}/forge-{full}-installer.jar"),
             format!("forge-{full}-installer.jar"),
             vec!["--installClient".into(), root.to_string_lossy().to_string()])
        }
        "neoforge" => {
            let neo_mc = minecraft_version.strip_prefix("1.").ok_or("Versão Minecraft inválida.")?;
            let metadata = http.get("https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml")
                .send().and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Não consegui consultar NeoForge: {e}"))?
                .text().map_err(|e| e.to_string())?;
            let prefix = format!("{neo_mc}.");
            let version = metadata.split("<version>").skip(1)
                .filter_map(|s| s.split("</version>").next())
                .filter(|v| v.starts_with(&prefix))
                .collect::<Vec<_>>()
                .pop()
                .ok_or("Não encontrei uma versão NeoForge compatível com este Minecraft.")?;
            let filename = format!("neoforge-{version}-installer.jar");
            (format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{version}/{filename}"),
             filename, vec!["--installClient".into(), root.to_string_lossy().to_string()])
        }
        "quilt" => {
            let url = "https://quiltmc.org/api/v1/download-latest-installer/java".to_string();
            (url, "quilt-installer.jar".into(),
             vec!["install".into(), "client".into(), minecraft_version.into(), format!("--install-dir={}", root.to_string_lossy())])
        }
        _ => return Err("Loader desconhecido. Escolhe Fabric, Forge, NeoForge ou Quilt.".into()),
    };
    let jar = installer_dir.join(filename);
    download(&http, &url, &jar)?;
    run_installer(&java, &jar, &args)?;
    Ok(format!("{loader} instalado para Minecraft {minecraft_version}. Escolhe o perfil {loader} no Gojo e inicia o jogo."))
}

/// Lista todas as versões do loader compatíveis com a versão-base selecionada.
pub fn available_versions(loader: &str, minecraft_version: &str) -> Result<Vec<String>, String> {
    let http = client()?;
    let mut versions: Vec<String> = match loader {
        "fabric" => {
            let data: Vec<serde_json::Value> = http.get(format!("https://meta.fabricmc.net/v2/versions/loader/{minecraft_version}"))
                .send().and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Falha ao consultar versões Fabric: {e}"))?
                .json().map_err(|e| e.to_string())?;
            data.iter().filter_map(|v| v.pointer("/loader/version").and_then(|x| x.as_str()).map(str::to_string)).collect()
        }
        "forge" => {
            #[derive(serde::Deserialize)]
            struct Promotions { promos: std::collections::HashMap<String, String> }
            let data: Promotions = http.get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
                .send().and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Falha ao consultar versões Forge: {e}"))?
                .json().map_err(|e| e.to_string())?;
            let prefix = format!("{minecraft_version}-");
            data.promos.into_iter().filter_map(|(key, value)| key.strip_prefix(&prefix).map(|_| value))
                .collect()
        }
        "neoforge" => {
            let prefix = format!("{}.", minecraft_version.strip_prefix("1.").ok_or("Versão Minecraft inválida.")?);
            let xml = http.get("https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml")
                .send().and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Falha ao consultar versões NeoForge: {e}"))?
                .text().map_err(|e| e.to_string())?;
            xml.split("<version>").skip(1).filter_map(|v| v.split("</version>").next())
                .filter(|v| v.starts_with(&prefix)).map(str::to_string).collect()
        }
        "quilt" => {
            let data: Vec<serde_json::Value> = http.get(format!("https://meta.quiltmc.org/v3/versions/loader/{minecraft_version}"))
                .send().and_then(reqwest::blocking::Response::error_for_status)
                .map_err(|e| format!("Falha ao consultar versões Quilt: {e}"))?
                .json().map_err(|e| e.to_string())?;
            data.iter().filter_map(|v| v.pointer("/loader/version").and_then(|x| x.as_str()).map(str::to_string)).collect()
        }
        _ => return Err("Loader desconhecido.".into()),
    };
    versions.sort();
    versions.dedup();
    versions.reverse();
    if versions.is_empty() { return Err(format!("Não existem versões de {loader} disponíveis para Minecraft {minecraft_version}.")); }
    Ok(versions)
}
