#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

pub mod microsoft_auth;
pub mod version_manager;
pub mod library_assets;
pub mod java_launcher;
pub mod installer;
pub mod loader_manager;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, process::Command, sync::mpsc::{self, Receiver}};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
enum Edition {
    #[default]
    Java,
    Bedrock,
}

impl Edition {
    fn label(self) -> &'static str {
        match self { Self::Java => "Minecraft Java", Self::Bedrock => "Minecraft Bedrock" }
    }
}

#[derive(Serialize, Deserialize)]
struct Settings {
    edition: Edition,
    nickname: String,
    java_version: String,
    ram_gb: u32,
    #[serde(default)]
    profiles: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self { edition: Edition::Java, nickname: String::new(), java_version: "1.21.11".into(), ram_gb: 2, profiles: Vec::new() }
    }
}

fn apply_performance_preset() -> Result<String, String> {
    let appdata = std::env::var_os("APPDATA").ok_or("APPDATA não encontrado.")?;
    let game_dir = PathBuf::from(appdata).join(".minecraft");
    fs::create_dir_all(&game_dir).map_err(|e| format!("Não consegui criar a pasta do Minecraft: {e}"))?;
    let options_path = game_dir.join("options.txt");
    let backup_path = game_dir.join("options.txt.gojo-backup");
    if options_path.is_file() && !backup_path.exists() {
        fs::copy(&options_path, &backup_path).map_err(|e| format!("Não consegui criar cópia das opções: {e}"))?;
    }
    let preset = [
        ("graphics", "0"),
        ("renderDistance", "6"),
        ("simulationDistance", "4"),
        ("particles", "1"),
        ("clouds", "0"),
        ("biomeBlendRadius", "0"),
        ("entityShadows", "false"),
        ("entityDistanceScaling", "0.75"),
        ("mipmapLevels", "0"),
        ("ao", "0"),
    ];
    let existing = if options_path.is_file() {
        fs::read_to_string(&options_path).map_err(|e| format!("Não consegui ler as opções do Minecraft: {e}"))?
    } else {
        String::new()
    };
    let mut output = Vec::new();
    let mut applied = std::collections::HashSet::new();
    for line in existing.lines() {
        if let Some((key, _)) = line.split_once(':') {
            if let Some((_, value)) = preset.iter().find(|(name, _)| *name == key) {
                output.push(format!("{key}:{value}"));
                applied.insert(key);
                continue;
            }
        }
        output.push(line.to_string());
    }
    for (key, value) in preset {
        if !applied.contains(key) {
            output.push(format!("{key}:{value}"));
        }
    }
    fs::write(&options_path, output.join("\n") + "\n")
        .map_err(|e| format!("Não consegui guardar as opções otimizadas: {e}"))?;
    Ok("Otimização aplicada: gráficos rápidos, 6 chunks de renderização, 4 de simulação, menos partículas e sombras desligadas. Cópia original: options.txt.gojo-backup.".into())
}

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("GojoLauncher").join("settings.json"))
}
fn load_settings() -> Settings {
    settings_path().and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_settings(s: &Settings) -> Result<(), String> {
    let path = settings_path().ok_or("Não encontrei a pasta APPDATA do Windows.")?;
    let dir = path.parent().ok_or("Caminho de configurações inválido.")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

fn launch_edition(edition: Edition) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        // O nome da aplicação pode variar entre a versão da Microsoft Store
        // e a versão clássica. Primeiro tentamos os executáveis conhecidos;
        // depois procuramos o atalho registado no menu Iniciar.
        let script = match edition {
            Edition::Java => r#"
$paths = @(
  "$env:ProgramFiles(x86)\Minecraft Launcher\MinecraftLauncher.exe",
  "$env:ProgramFiles\Minecraft Launcher\MinecraftLauncher.exe",
  "$env:LOCALAPPDATA\Programs\Minecraft Launcher\MinecraftLauncher.exe"
)
foreach ($p in $paths) {
  if (Test-Path $p) { Start-Process -FilePath $p; exit 0 }
}
$a = Get-StartApps | Where-Object {
  $_.Name -match 'Minecraft.*Launcher|Launcher.*Minecraft' -or
  $_.AppID -match 'MinecraftLauncher|4297127D64EC6'
} | Select-Object -First 1
if ($a -and $a.AppID) {
  Start-Process ("shell:AppsFolder\" + $a.AppID)
  exit 0
}
exit 2
"#,
            Edition::Bedrock => r#"
# Confirmar o pacote Bedrock da Microsoft Store; não confundir com o Launcher Java.
$pkg = Get-AppxPackage -Name 'Microsoft.MinecraftUWP' | Select-Object -First 1
if ($pkg) {
  $app = Get-StartApps | Where-Object {
    $_.AppID -like ($pkg.PackageFamilyName + '!Minecraft*') -or
    $_.AppID -like ($pkg.PackageFamilyName + '!App')
  } | Select-Object -First 1
  if ($app -and $app.AppID) {
    Start-Process ("shell:AppsFolder\" + $app.AppID)
    exit 0
  }
  Start-Process ("shell:AppsFolder\" + $pkg.PackageFamilyName + '!App')
  exit 0
}
$a = Get-StartApps | Where-Object {
  $_.Name -match '^Minecraft( for Windows)?,
        };
        let output = Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
            .output()
            .map_err(|e| format!("Erro ao iniciar o PowerShell: {e}"))?;
        if output.status.success() {
            Ok(format!("A abrir {}...", edition.label()))
        } else {
            Err(format!("{} não foi encontrada. Confirma se está instalada e inicia-a uma vez pelo menu Iniciar.", edition.label()))
        }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = edition; Err("A abertura automática está disponível apenas no Windows.".into()) }
}



fn detect_java() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let output = Command::new("cmd").creation_flags(0x08000000).args(["/C", "where java"]).output()
            .map_err(|e| format!("Não consegui verificar o Java: {e}"))?;
        if !output.status.success() { return Err("Java não encontrado. Instala o Java 21 e tenta novamente.".into()); }
        let path = String::from_utf8_lossy(&output.stdout).lines().next().unwrap_or("").trim().to_string();
        let version = Command::new("java").creation_flags(0x08000000).arg("-version").output()
            .map_err(|e| format!("Java encontrado, mas não iniciou: {e}"))?;
        let details = String::from_utf8_lossy(&version.stderr);
        let first = details.lines().next().unwrap_or("Java instalado");
        Ok(format!("{first} — {path}"))
    }
    #[cfg(not(target_os = "windows"))]
    { Err("A deteção automática está disponível apenas no Windows.".into()) }
}

fn open_minecraft_store() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").creation_flags(0x08000000).args(["/C", "start", "", "ms-windows-store://pdp/?ProductId=9PGW18NPBZV5"])
            .spawn().map_err(|e| e.to_string())?;
        Ok("A abrir a página oficial do Minecraft Launcher na Microsoft Store.".into())
    }
    #[cfg(not(target_os = "windows"))]
    { Err("Abre a Microsoft Store no Windows para instalar o Minecraft Launcher.".into()) }
}

fn minecraft_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join(".minecraft"))
}
fn open_folder(path: &PathBuf) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        fs::create_dir_all(path).map_err(|e| format!("Não consegui criar a pasta: {e}"))?;
        Command::new("explorer.exe").creation_flags(0x08000000).arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = path; Err("Esta função está disponível apenas no Windows.".into()) }
}
fn check_java_launcher() -> bool {
    #[cfg(target_os = "windows")]
    {
        let script = r#"
$paths = @(
  "$env:ProgramFiles(x86)\Minecraft Launcher\MinecraftLauncher.exe",
  "$env:ProgramFiles\Minecraft Launcher\MinecraftLauncher.exe",
  "$env:LOCALAPPDATA\Programs\Minecraft Launcher\MinecraftLauncher.exe"
)
foreach ($p in $paths) { if (Test-Path $p) { exit 0 } }
$a = Get-StartApps | Where-Object {
  $_.Name -match 'Minecraft.*Launcher|Launcher.*Minecraft' -or
  $_.AppID -match 'MinecraftLauncher|4297127D64EC6'
} | Select-Object -First 1
if ($a) { exit 0 } else { exit 1 }
"#;
        Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    { false }
}



fn fetch_all_versions() -> Result<Vec<String>, String> {
    let response = reqwest::blocking::get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .map_err(|e| format!("Falha ao consultar os servidores oficiais: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("O servidor de versões respondeu: {}", response.status()));
    }
    let manifest: VersionManifest = response.json().map_err(|e| format!("Manifesto inválido: {e}"))?;
    Ok(manifest.versions.into_iter().map(|v| v.id).collect())
}

fn fetch_versions(kind: &str) -> Result<Vec<String>, String> {
    let response = reqwest::blocking::get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .map_err(|e| format!("Falha ao consultar os servidores oficiais: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("O servidor de versões respondeu: {}", response.status()));
    }
    let manifest: VersionManifest = response.json().map_err(|e| format!("Manifesto inválido: {e}"))?;
    Ok(manifest.versions.into_iter()
        .filter(|v| v.kind == kind)
        .map(|v| v.id)
        .collect())
}

#[derive(Deserialize)]
struct ModrinthSearch {
    hits: Vec<ModrinthHit>,
}
#[derive(Clone, Deserialize)]
struct ModrinthHit {
    project_id: String,
    title: String,
    description: String,
    slug: String,
    downloads: u64,
}
#[derive(Deserialize)]
struct ModrinthFile {
    url: String,
    filename: String,
    primary: bool,
}
#[derive(Deserialize)]
struct ModrinthDependency {
    project_id: Option<String>,
    version_id: Option<String>,
    #[serde(default)]
    dependency_type: String,
}
#[derive(Deserialize)]
struct ModrinthVersion {
    #[serde(default)]
    version_number: String,
    #[serde(default)]
    dependencies: Vec<ModrinthDependency>,
    files: Vec<ModrinthFile>,
}

fn search_modrinth(query: &str, loader: &str) -> Result<Vec<ModrinthHit>, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("GojoLauncher/0.8 (https://github.com/luisotaviofermamdes-glitch/launcher-gojo)")
        .timeout(std::time::Duration::from_secs(30))
        .build().map_err(|e| e.to_string())?;
    let facets = format!(r#"[["project_type:mod"],["categories:{loader}"]]"#);
    let result = client.get("https://api.modrinth.com/v2/search")
        .query(&[("query", query), ("facets", facets.as_str()), ("limit", "20")])
        .send().and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Não consegui pesquisar no catálogo Modrinth: {e}"))?
        .json::<ModrinthSearch>()
        .map_err(|e| format!("Resposta inválida do catálogo: {e}"))?;
    Ok(result.hits)
}

fn install_modrinth_project(project_id: &str, game_version: &str, loader: &str) -> Result<String, String> {
    let base_game_version = minecraft_dir()
        .and_then(|root| fs::read_to_string(root.join("versions").join(game_version).join(format!("{game_version}.json")))
            .ok())
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .and_then(|meta| meta["inheritsFrom"].as_str().map(str::to_string))
        .unwrap_or_else(|| game_version.to_string());
    let client = reqwest::blocking::Client::builder()
        .user_agent("GojoLauncher/0.9 (https://github.com/luisotaviofermamdes-glitch/launcher-gojo)")
        .timeout(std::time::Duration::from_secs(180))
        .build().map_err(|e| e.to_string())?;
    let root = minecraft_dir().ok_or("APPDATA não encontrado.")?;
    let mods = root.join("mods");
    fs::create_dir_all(&mods).map_err(|e| format!("Não consegui criar a pasta mods: {e}"))?;
    let mut installed = std::collections::HashSet::new();
    let mut downloaded = Vec::new();
    install_modrinth_project_tree(
        &client, project_id, None, &base_game_version, loader, &mods,
        &mut installed, &mut downloaded, 0,
    )?;
    if downloaded.is_empty() {
        return Err("O Modrinth não disponibilizou ficheiros compatíveis para instalar.".into());
    }
    Ok(format!(
        "{} ficheiro(s) instalado(s), incluindo dependências obrigatórias: {}. Reinicia o Minecraft para carregar os mods.",
        downloaded.len(), downloaded.join(", ")
    ))
}

#[allow(clippy::too_many_arguments)]
fn install_modrinth_project_tree(
    client: &reqwest::blocking::Client,
    project_id: &str,
    pinned_version_id: Option<&str>,
    game_version: &str,
    loader: &str,
    mods_dir: &std::path::Path,
    installed: &mut std::collections::HashSet<String>,
    downloaded: &mut Vec<String>,
    depth: usize,
) -> Result<(), String> {
    if depth > 12 {
        return Err("A cadeia de dependências deste mod é demasiado profunda.".into());
    }
    if !installed.insert(project_id.to_string()) {
        return Ok(());
    }

    let versions_url = if let Some(version_id) = pinned_version_id {
        format!("https://api.modrinth.com/v2/version/{version_id}")
    } else {
        format!("https://api.modrinth.com/v2/project/{project_id}/version")
    };
    let mut request = client.get(versions_url);
    if pinned_version_id.is_none() {
        request = request.query(&[
            ("game_versions", format!(r#"[ "{game_version}" ]"#)),
            ("loaders", format!(r#"[ "{loader}" ]"#)),
        ]);
    }
    let response = request.send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Não consegui obter versões/dependências do mod {project_id}: {e}"))?;
    let version = if pinned_version_id.is_some() {
        response.json::<ModrinthVersion>()
            .map_err(|e| format!("Resposta de dependência inválida ({project_id}): {e}"))?
    } else {
        response.json::<Vec<ModrinthVersion>>()
            .map_err(|e| format!("Resposta de versões inválida ({project_id}): {e}"))?
            .into_iter().next()
            .ok_or_else(|| format!("Não existe versão compatível para a dependência {project_id} no Minecraft {game_version} ({loader})."))?
    };

    for dependency in &version.dependencies {
        if dependency.dependency_type != "required" {
            continue;
        }
        let dependency_project = dependency.project_id.as_deref();
        let dependency_version = dependency.version_id.as_deref();
        if let Some(dep_project_id) = dependency_project {
            install_modrinth_project_tree(
                client, dep_project_id, dependency_version, game_version, loader,
                mods_dir, installed, downloaded, depth + 1,
            )?;
        } else if let Some(dep_version_id) = dependency_version {
            let version_key = format!("version:{dep_version_id}");
            install_modrinth_project_tree(
                client, &version_key, Some(dep_version_id), game_version, loader,
                mods_dir, installed, downloaded, depth + 1,
            )?;
        }
    }

    let file = version.files.iter().find(|f| f.primary).or_else(|| version.files.first())
        .ok_or_else(|| format!("O mod {project_id} não disponibilizou um ficheiro para download."))?;
    let destination = mods_dir.join(&file.filename);
    let mut response = client.get(&file.url).send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Falha ao transferir {}: {e}", file.filename))?;
    let mut output = fs::File::create(&destination).map_err(|e| format!("Não consegui criar {}: {e}", file.filename))?;
    std::io::copy(&mut response, &mut output)
        .map_err(|e| format!("Download incompleto de {}: {e}", file.filename))?;
    downloaded.push(format!("{} ({})", file.filename, version.version_number));
    Ok(())
}

fn import_local_mods() -> Result<String, String> {
    let selected = rfd::FileDialog::new()
        .set_title("Escolher mods do Minecraft")
        .add_filter("Mods do Minecraft", &["jar"])
        .pick_files()
        .ok_or("Seleção de mods cancelada.")?;
    let mods_dir = minecraft_dir()
        .ok_or("Não encontrei a pasta APPDATA do Windows.")?
        .join("mods");
    fs::create_dir_all(&mods_dir)
        .map_err(|e| format!("Não consegui criar a pasta mods: {e}"))?;
    let mut installed = 0usize;
    let mut skipped = 0usize;
    for source in selected {
        let is_jar = source.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"));
        if !is_jar {
            skipped += 1;
            continue;
        }
        let name = source.file_name()
            .ok_or("Um dos ficheiros selecionados não tem nome válido.")?;
        let mut destination = mods_dir.join(name);
        if destination.exists() {
            let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("mod");
            let extension = source.extension().and_then(|s| s.to_str()).unwrap_or("jar");
            let mut suffix = 1u32;
            loop {
                destination = mods_dir.join(format!("{stem}-{suffix}.{extension}"));
                if !destination.exists() { break; }
                suffix += 1;
            }
        }
        fs::copy(&source, &destination)
            .map_err(|e| format!("Não consegui copiar {}: {e}", source.display()))?;
        installed += 1;
    }
    if installed == 0 {
        return Err("Nenhum ficheiro .jar válido foi selecionado.".into());
    }
    Ok(format!("{installed} mod(s) copiado(s) para .minecraft\\mods. Reinicia o Minecraft para os carregar.{}",
        if skipped > 0 { format!(" {skipped} ficheiro(s) ignorado(s).") } else { String::new() }))
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").creation_flags(0x08000000).args(["/C", "start", "", url]).spawn()
            .map(|_| ()).map_err(|e| format!("Não consegui abrir o navegador: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = url; Err("A abertura automática de links está configurada apenas para Windows.".into()) }
}

fn open_official_download() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").creation_flags(0x08000000).args(["/C", "start", "", "https://www.minecraft.net/download"]).spawn()
            .map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    { Err("Abre https://www.minecraft.net/download no navegador.".into()) }
}


fn installed_loader_profiles() -> Vec<String> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let versions_dir = PathBuf::from(appdata).join(".minecraft").join("versions");
    let Ok(entries) = fs::read_dir(versions_dir) else { return Vec::new() };
    let mut profiles = Vec::new();
    for entry in entries.flatten() {
        let id = entry.file_name().to_string_lossy().to_string();
        let is_loader = id.contains("fabric-loader") || id.contains("-forge-")
            || id.contains("neoforge-") || id.contains("quilt-loader");
        if !is_loader { continue; }
        let json_path = entry.path().join(format!("{id}.json"));
        let Ok(contents) = fs::read_to_string(json_path) else { continue };
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(&contents) else { continue };
        if meta["inheritsFrom"].as_str().is_some() { profiles.push(id); }
    }
    profiles.sort();
    profiles
}

fn installed_loader_profiles_for(game_version: &str, loader: &str) -> Vec<String> {
    let profiles = installed_loader_profiles();
    profiles.into_iter().filter(|id| {
        let path = minecraft_dir().map(|root| root.join("versions").join(id).join(format!("{id}.json")));
        let Some(path) = path else { return false };
        let Ok(contents) = fs::read_to_string(path) else { return false };
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(&contents) else { return false };
        let base_matches = meta["inheritsFrom"].as_str() == Some(game_version);
        let id_lower = id.to_ascii_lowercase();
        let loader_matches = match loader {
            "fabric" => id_lower.contains("fabric-loader"),
            "forge" => id_lower.contains("-forge-"),
            "neoforge" => id_lower.contains("neoforge-"),
            "quilt" => id_lower.contains("quilt-loader"),
            _ => false,
        };
        base_matches && loader_matches
    }).collect()
}

#[derive(Deserialize)]
struct VersionManifest { versions: Vec<VersionEntry> }
#[derive(Deserialize)]
struct VersionEntry { id: String, #[serde(rename = "type")] kind: String }

struct GojoLauncher {
    settings: Settings,
    status: String,
    available_versions: Vec<String>,
    launch_receiver: Option<Receiver<Result<String, String>>>,
    launching: bool,
    selected_java_major: u64,
    java_install_receiver: Option<Receiver<Result<String, String>>>,
    java_installing: bool,
    version_filter: String,
    mod_query: String,
    mod_loader: String,
    mod_results: Vec<ModrinthHit>,
    mod_search_receiver: Option<Receiver<Result<Vec<ModrinthHit>, String>>>,
    mod_install_receiver: Option<Receiver<Result<String, String>>>,
    mod_busy: bool,
    loader_install_receiver: Option<Receiver<Result<String, String>>>,
    loader_installing: bool,
    active_tab: String,
    loader_versions: Vec<String>,
    mod_game_versions: Vec<String>,
    mod_game_version: String,
    mod_version_filter: String,
    installed_mod_profiles: Vec<String>,
    selected_mod_profile: String,
}

impl Default for GojoLauncher {
    fn default() -> Self { Self { settings: load_settings(), status: "Escolhe uma edição para começar.".into(), available_versions: vec!["1.21.11".into()], launch_receiver: None, launching: false, selected_java_major: 21, java_install_receiver: None, java_installing: false, version_filter: "release".into(), mod_query: String::new(), mod_loader: "fabric".into(), mod_results: Vec::new(), mod_search_receiver: None, mod_install_receiver: None, mod_busy: false, loader_install_receiver: None, loader_installing: false, active_tab: "home".into(), loader_versions: Vec::new(), mod_game_versions: vec!["1.21.11".into()], mod_game_version: "1.21.11".into(), mod_version_filter: "all".into(), installed_mod_profiles: installed_loader_profiles(), selected_mod_profile: String::new() } }
}

impl eframe::App for GojoLauncher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let java_install_result = self.java_install_receiver.as_ref().map(|receiver| receiver.try_recv());
        match java_install_result {
            Some(Ok(result)) => {
                self.status = match result { Ok(message) => message, Err(error) => format!("Erro ao instalar Java: {error}") };
                self.java_installing = false;
                self.java_install_receiver = None;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "A instalação do Java terminou inesperadamente.".into();
                self.java_installing = false;
                self.java_install_receiver = None;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let mod_search_result = self.mod_search_receiver.as_ref().map(|receiver| receiver.try_recv());
        match mod_search_result {
            Some(Ok(result)) => {
                match result {
                    Ok(hits) => { self.mod_results = hits; self.status = format!("Catálogo carregado: {} mods encontrados.", self.mod_results.len()); }
                    Err(error) => self.status = error,
                }
                self.mod_search_receiver = None;
                self.mod_busy = false;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "A pesquisa de mods terminou inesperadamente.".into();
                self.mod_search_receiver = None;
                self.mod_busy = false;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let mod_install_result = self.mod_install_receiver.as_ref().map(|receiver| receiver.try_recv());
        match mod_install_result {
            Some(Ok(result)) => {
                self.status = result.unwrap_or_else(|error| format!("Erro ao instalar mod: {error}"));
                self.mod_install_receiver = None;
                self.mod_busy = false;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "A instalação do mod terminou inesperadamente.".into();
                self.mod_install_receiver = None;
                self.mod_busy = false;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let loader_install_result = self.loader_install_receiver.as_ref().map(|receiver| receiver.try_recv());
        match loader_install_result {
            Some(Ok(result)) => {
                match result {
                    Ok(message) => {
                        self.status = message;
                        self.installed_mod_profiles = installed_loader_profiles_for(&self.mod_game_version, &self.mod_loader);
                        if !self.installed_mod_profiles.contains(&self.selected_mod_profile) {
                            self.selected_mod_profile = self.installed_mod_profiles.first().cloned().unwrap_or_default();
                        }
                    }
                    Err(error) => self.status = format!("Erro ao instalar loader: {error}"),
                }
                self.loader_install_receiver = None;
                self.loader_installing = false;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "A instalação do loader terminou inesperadamente.".into();
                self.loader_install_receiver = None;
                self.loader_installing = false;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let launch_result = self.launch_receiver.as_ref().map(|receiver| receiver.try_recv());
        match launch_result {
            Some(Ok(result)) => {
                self.status = match result {
                    Ok(message) => message,
                    Err(error) => format!("Não foi possível iniciar o jogo: {error}"),
                };
                self.launching = false;
                self.launch_receiver = None;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "O processo de preparação do Minecraft terminou inesperadamente.".into();
                self.launching = false;
                self.launch_receiver = None;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(107, 75, 255);
        style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(70, 56, 112);
        style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(38, 32, 55);
        style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(16, 13, 27);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(9);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(9);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(9);
        style.visuals.panel_fill = egui::Color32::from_rgb(10, 9, 25);
        style.visuals.window_fill = egui::Color32::from_rgb(20, 17, 29);
        style.spacing.item_spacing = egui::vec2(12.0, 11.0);
        style.spacing.button_padding = egui::vec2(15.0, 11.0);
        style.spacing.interact_size.y = 38.0;
        style.visuals.selection.bg_fill = egui::Color32::from_rgb(65, 92, 170);
        ctx.set_style(style);

        egui::TopBottomPanel::top("gojo_header").show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(20, 17, 29))
                .inner_margin(egui::Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(egui::RichText::new("GOJO").size(25.0).strong().color(egui::Color32::from_rgb(169, 153, 255)));
                        ui.label(egui::RichText::new("LAUNCHER").size(10.0).strong().color(egui::Color32::from_rgb(190, 182, 215)));
                        ui.separator();
                        if ui.selectable_label(self.settings.edition == Edition::Java, "☕ Java").clicked() {
                            self.settings.edition = Edition::Java;
                            self.status = "Minecraft Java selecionado.".into();
                        }
                        if ui.selectable_label(self.settings.edition == Edition::Bedrock, "▣ Bedrock").clicked() {
                            self.settings.edition = Edition::Bedrock;
                            self.status = "Minecraft Bedrock selecionado.".into();
                        }
                        ui.separator();
                        if ui.button("📁 .minecraft").clicked() {
                            self.status = match minecraft_dir().ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir .minecraft.".to_string())) {
                                Ok(message) => message,
                                Err(error) => error,
                            };
                        }
                        if ui.button("🌐 Site oficial").clicked() {
                            self.status = match open_official_download() {
                                Ok(()) => "A abrir a página oficial.".into(),
                                Err(error) => error,
                            };
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new("MODO OFFLINE").size(10.0).color(egui::Color32::from_rgb(160, 153, 180)));
                        });
                    });
                });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.selectable_label(self.active_tab == "home", "⌂ Início").clicked() { self.active_tab = "home".into(); }
                if ui.selectable_label(self.active_tab == "mods", "▦ Mods").clicked() { self.active_tab = "mods".into(); }
            });
            ui.separator();
            if self.active_tab == "home" {
            ui.add_space(10.0);
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(24, 31, 49))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(62, 79, 119)))
                .corner_radius(egui::CornerRadius::same(16))
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading(egui::RichText::new("GOJO").size(38.0).strong().color(egui::Color32::from_rgb(169, 153, 255)));
                        ui.label(egui::RichText::new("MINECRAFT LAUNCHER").size(13.0).strong().color(egui::Color32::from_rgb(180, 192, 220)));
                        ui.label(egui::RichText::new("O teu jogo. As tuas versões. O teu perfil.").color(egui::Color32::LIGHT_GRAY));
                    });
                });
            ui.add_space(14.0);
            ui.columns(2, |columns| {
                let java_selected = self.settings.edition == Edition::Java;
                if columns[0].add_sized(
                    [columns[0].available_width(), 44.0],
                    egui::Button::new(egui::RichText::new("☕  JAVA EDITION").strong())
                        .fill(if java_selected { egui::Color32::from_rgb(107, 75, 255) } else { egui::Color32::from_rgb(30, 36, 51) })
                ).clicked() {
                    self.settings.edition = Edition::Java;
                    self.status.clear();
                }
                if columns[1].add_sized(
                    [columns[1].available_width(), 44.0],
                    egui::Button::new(egui::RichText::new("🟩  BEDROCK EDITION").strong())
                        .fill(if !java_selected { egui::Color32::from_rgb(55, 132, 95) } else { egui::Color32::from_rgb(30, 36, 51) })
                ).clicked() {
                    self.settings.edition = Edition::Bedrock;
                    self.status.clear();
                }
            });
            ui.add_space(12.0);
            ui.group(|ui| {
                ui.heading(self.settings.edition.label());
                ui.label("Perfil local (não é uma conta Microsoft)");
                ui.horizontal(|ui| {
                    ui.label("Nickname:");
                    ui.text_edit_singleline(&mut self.settings.nickname);
                    if ui.button("Guardar perfil").clicked() {
                        let name = self.settings.nickname.trim().to_string();
                        if !name.is_empty() && !self.settings.profiles.iter().any(|p| p.eq_ignore_ascii_case(&name)) {
                            self.settings.profiles.push(name);
                            self.status = "Perfil local adicionado.".into();
                        } else if name.is_empty() {
                            self.status = "Escreve um nickname antes de guardar.".into();
                        } else {
                            self.status = "Esse perfil já existe.".into();
                        }
                    }
                });
                if !self.settings.profiles.is_empty() {
                    let mut selected = self.settings.profiles.iter().position(|p| p == &self.settings.nickname).unwrap_or(0);
                    egui::ComboBox::from_id_salt("saved_profiles")
                        .selected_text(format!("Perfis guardados: {}", self.settings.profiles.get(selected).cloned().unwrap_or_default()))
                        .show_ui(ui, |ui| {
                            for (i, profile) in self.settings.profiles.iter().enumerate() {
                                ui.selectable_value(&mut selected, i, profile);
                            }
                        });
                    if let Some(profile) = self.settings.profiles.get(selected) {
                        self.settings.nickname = profile.clone();
                    }
                    if ui.button("Apagar perfil selecionado").clicked() && selected < self.settings.profiles.len() {
                        self.settings.profiles.remove(selected);
                        self.status = "Perfil removido da lista local.".into();
                    }
                }
                if self.settings.edition == Edition::Java {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label("Modo offline: não precisas de iniciar sessão com Microsoft.");
                    ui.separator();
                    ui.label("Tipo de versão do Minecraft");
                    egui::ComboBox::from_id_salt("version_filter")
                        .selected_text(match self.version_filter.as_str() { "snapshot" => "Apenas Snapshot", "old_beta" => "Apenas Beta", "old_alpha" => "Apenas Alpha", _ => "Apenas Release" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.version_filter, "release".into(), "Release (estáveis)");
                            ui.selectable_value(&mut self.version_filter, "snapshot".into(), "Snapshot");
                            ui.selectable_value(&mut self.version_filter, "old_beta".into(), "Beta");
                            ui.selectable_value(&mut self.version_filter, "old_alpha".into(), "Alpha");
                        });
                    if ui.button("↻ Carregar versões deste tipo").clicked() {
                        match fetch_versions(&self.version_filter) {
                            Ok(versions) => {
                                self.available_versions = versions;
                                if !self.available_versions.contains(&self.settings.java_version) {
                                    if let Some(first) = self.available_versions.first() { self.settings.java_version = first.clone(); }
                                }
                                self.status = format!("{} versões carregadas.", self.available_versions.len());
                            }
                            Err(e) => self.status = e,
                        }
                    }
                    egui::ComboBox::from_id_salt("java_version")
                        .selected_text(&self.settings.java_version)
                        .show_ui(ui, |ui| {
                            for v in &self.available_versions {
                                ui.selectable_value(&mut self.settings.java_version, v.clone(), v);
                            }
                        });
                    ui.add_space(8.0);
                    ui.label("Memória máxima desejada para Java");
                    ui.add(egui::Slider::new(&mut self.settings.ram_gb, 1..=4).suffix(" GB"));
                    ui.label("Em computadores com 4 GB de RAM, recomenda-se deixar 2 GB para o Minecraft.");
                    if ui.button("⚡ APLICAR OTIMIZAÇÃO DE DESEMPENHO").clicked() {
                        self.status = match apply_performance_preset() {
                            Ok(message) => message,
                            Err(error) => error,
                        };
                    }
                } else {
                    ui.label("O Bedrock é iniciado pela aplicação oficial instalada no Windows.");
                }
            });
            ui.add_space(12.0);
            ui.add_space(8.0);
            let play_label = if self.launching { "A PREPARAR O MINECRAFT..." } else { "▶  JOGAR" };
            if ui.add_enabled(
                !self.launching,
                egui::Button::new(egui::RichText::new(play_label).size(21.0).strong())
                    .fill(egui::Color32::from_rgb(67, 94, 164))
                    .min_size(egui::vec2(ui.available_width(), 54.0))
            ).clicked() {
                match self.settings.edition {
                    Edition::Bedrock => {
                        self.status = match launch_edition(Edition::Bedrock) { Ok(m) => m, Err(e) => e };
                    }
                    Edition::Java => {
                        let username = self.settings.nickname.trim().to_string();
                        if username.len() < 3 || username.len() > 16
                            || !username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                        {
                            self.status = "Escreve um nickname válido (3 a 16 letras, números ou _).".into();
                        } else {
                            match save_settings(&self.settings) {
                                Err(error) => self.status = format!("Não consegui guardar as definições: {error}"),
                                Ok(()) => {
                                    let digest = format!("{:x}", md5::compute(format!("OfflinePlayer:{username}")));
                                    let mut bytes = [0u8; 16];
                                    for (i, chunk) in digest.as_bytes().as_chunks::<2>().0.iter().enumerate() {
                                        bytes[i] = u8::from_str_radix(std::str::from_utf8(chunk).unwrap_or("00"), 16).unwrap_or(0);
                                    }
                                    bytes[6] = (bytes[6] & 0x0f) | 0x30;
                                    bytes[8] = (bytes[8] & 0x3f) | 0x80;
                                    let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
                                    let uuid = format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32]);
                                    let player = crate::java_launcher::PlayerAuth { username, uuid, access_token: "0".into() };
                                    let version = self.settings.java_version.clone();
                                    let ram = self.settings.ram_gb;
                                    let (sender, receiver) = mpsc::channel();
                                    self.launch_receiver = Some(receiver);
                                    self.launching = true;
                                    self.status = format!("A preparar Minecraft {version}. A transferir/verificar ficheiros; isto pode demorar na primeira vez...");
                                    // Downloads and startup run off the UI thread so the window stays responsive.
                                    std::thread::spawn(move || {
                                        let result = crate::java_launcher::launch_java(&version, &player, ram)
                                            .map(|_| format!("Minecraft Java {version} iniciado em modo offline. Registo: %APPDATA%\\GojoLauncher\\logs\\latest.log"));
                                        let _ = sender.send(result);
                                    });
                                }
                            }
                        }
                    }
                }
            ui.add_space(12.0);
            if self.settings.edition == Edition::Java
                && ui.button("⬇  INSTALAR VERSÃO JAVA COMPLETA").clicked()
            {
                let version = self.settings.java_version.clone();
                self.status = match crate::installer::install_complete_java_version(&version) {
                    Ok(path) => format!("Minecraft Java {version} instalado. Client: {}", path.display()),
                    Err(e) => format!("Erro na instalação: {e}"),
                };
            }
            ui.horizontal(|ui| {
                if ui.button("Guardar perfil e definições").clicked() {
                    self.status = match save_settings(&self.settings) {
                        Ok(()) => "Perfil e definições guardados neste computador.".into(),
                        Err(e) => format!("Erro ao guardar: {e}"),
                    };
                }
                if ui.button("Página oficial de download").clicked() {
                    self.status = match open_official_download() {
                        Ok(()) => "A abrir a página oficial de download.".into(),
                        Err(e) => e,
                    };
                }
            });
            ui.add_space(12.0);
            ui.collapsing("Instalação e diagnóstico (Java)", |ui| {
                ui.label("O Gojo precisa de Java compatível. O modo offline não exige conta Microsoft.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Verificar Java instalado").clicked() {
                        self.status = match detect_java() { Ok(v) => format!("Java OK: {v}"), Err(e) => e };
                    }
                    ui.label("Versão Java:");
                    egui::ComboBox::from_id_salt("gojo_java_major")
                        .selected_text(format!("Java {}", self.selected_java_major))
                        .show_ui(ui, |ui| {
                            for major in 8..=27 {
                                ui.selectable_value(&mut self.selected_java_major, major, format!("Java {major}"));
                            }
                        });
                    let installed = crate::java_launcher::installed_java_majors();
                    if installed.is_empty() {
                        ui.label("Runtimes geridos pelo Gojo: nenhum instalado.");
                    } else {
                        ui.label(format!("Java instalado pelo Gojo: {}", installed.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")));
                    }
                    if ui.add_enabled(!self.java_installing, egui::Button::new(if self.java_installing { "A INSTALAR JAVA..." } else { "⬇  INSTALAR JAVA SELECIONADO" })).clicked() {
                        let major = self.selected_java_major;
                        let (sender, receiver) = mpsc::channel();
                        self.java_install_receiver = Some(receiver);
                        self.java_installing = true;
                        self.status = format!("A transferir e instalar Java {major} dentro do Gojo...");
                        std::thread::spawn(move || {
                            let result = crate::java_launcher::install_java_major(major)
                                .map(|path| format!("Java {major} instalado no Gojo: {}", path.display()));
                            let _ = sender.send(result);
                        });
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Instalar Minecraft Launcher").clicked() {
                        self.status = match open_minecraft_store() { Ok(v) => v, Err(e) => e };
                    }
                    if ui.button("Abrir página oficial").clicked() {
                        self.status = match open_url("https://www.minecraft.net/download") { Ok(()) => "A abrir o download oficial.".into(), Err(e) => e };
                    }
                });
                if ui.button("Abrir gestão de conta Microsoft/Minecraft").clicked() {
                    self.status = match open_url("https://www.minecraft.net/msaprofile") {
                        Ok(()) => "A abrir a gestão oficial da conta. O login é feito pela Microsoft.".into(),
                        Err(e) => e,
                    };
                }
                ui.label("O modo offline permite jogar sem conta. Servidores premium podem exigir autenticação.");
            });
            ui.collapsing("Ferramentas e pastas do Minecraft Java", |ui| {
                ui.label(if check_java_launcher() { "Launcher Java encontrado no menu Iniciar." } else { "Launcher Java não encontrado no menu Iniciar." });
                if ui.button("Abrir pasta .minecraft").clicked() {
                    self.status = match minecraft_dir().ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir .minecraft.".to_string())) {
                        Ok(m) => m, Err(e) => e,
                    };
                }
                if ui.button("＋ Adicionar os meus mods (.jar)").clicked() {
                    self.status = match import_local_mods() {
                        Ok(message) => message,
                        Err(error) if error == "Seleção de mods cancelada." => "Seleção de mods cancelada.".into(),
                        Err(error) => format!("Erro ao adicionar mods: {error}"),
                    };
                }
                if ui.button("Abrir pasta mods").clicked() {
                    self.status = match minecraft_dir().map(|p| p.join("mods")).ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir a pasta mods.".to_string())) {
                        Ok(m) => m, Err(e) => e,
                    };
                }
                if ui.button("Abrir pasta resourcepacks").clicked() {
                    self.status = match minecraft_dir().map(|p| p.join("resourcepacks")).ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir resourcepacks.".to_string())) {
                        Ok(m) => m, Err(e) => e,
                    };
                }
                if ui.button("Abrir pasta saves").clicked() {
                    self.status = match minecraft_dir().map(|p| p.join("saves")).ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir saves.".to_string())) {
                        Ok(m) => m, Err(e) => e,
                    };
                }
            });
            ui.add_space(10.0);
            } else {
            ui.group(|ui| {
                ui.heading("JOGAR COM MODS");
                ui.label("Seleciona a versão do Minecraft, instala o loader e escolhe o perfil modificado para iniciar.");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Tipo de versão:");
                    egui::ComboBox::from_id_salt("mod_version_filter")
                        .selected_text(match self.mod_version_filter.as_str() {
                            "release" => "Release",
                            "snapshot" => "Snapshot",
                            "old_beta" => "Beta",
                            "old_alpha" => "Alpha",
                            _ => "Todas as versões",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.mod_version_filter, "all".into(), "Todas as versões");
                            ui.selectable_value(&mut self.mod_version_filter, "release".into(), "Release");
                            ui.selectable_value(&mut self.mod_version_filter, "snapshot".into(), "Snapshot");
                            ui.selectable_value(&mut self.mod_version_filter, "old_beta".into(), "Beta");
                            ui.selectable_value(&mut self.mod_version_filter, "old_alpha".into(), "Alpha");
                        });
                    if ui.button("↻ Carregar versões").clicked() {
                        let result = if self.mod_version_filter == "all" {
                            fetch_all_versions()
                        } else {
                            fetch_versions(&self.mod_version_filter)
                        };
                        match result {
                            Ok(versions) => {
                                self.mod_game_versions = versions;
                                if !self.mod_game_versions.contains(&self.mod_game_version) {
                                    if let Some(first) = self.mod_game_versions.first() {
                                        self.mod_game_version = first.clone();
                                    }
                                }
                                self.status = format!("{} versões do Minecraft carregadas para Mods.", self.mod_game_versions.len());
                            }
                            Err(error) => self.status = error,
                        }
                    }
                });
                egui::ComboBox::from_id_salt("mod_game_version")
                    .selected_text(&self.mod_game_version)
                    .show_ui(ui, |ui| {
                        for version in &self.mod_game_versions {
                            ui.selectable_value(&mut self.mod_game_version, version.clone(), version);
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Loader:");
                    egui::ComboBox::from_id_salt("mod_loader")
                        .selected_text(&self.mod_loader)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.mod_loader, "fabric".into(), "Fabric");
                            ui.selectable_value(&mut self.mod_loader, "forge".into(), "Forge");
                            ui.selectable_value(&mut self.mod_loader, "neoforge".into(), "NeoForge");
                            ui.selectable_value(&mut self.mod_loader, "quilt".into(), "Quilt");
                        });
                    if ui.button("↻ Atualizar perfis instalados").clicked() {
                        self.installed_mod_profiles = installed_loader_profiles_for(&self.mod_game_version, &self.mod_loader);
                        if !self.installed_mod_profiles.contains(&self.selected_mod_profile) {
                            self.selected_mod_profile = self.installed_mod_profiles.first().cloned().unwrap_or_default();
                        }
                        self.status = format!("{} perfil(is) {} encontrado(s) para Minecraft {}.", self.installed_mod_profiles.len(), self.mod_loader, self.mod_game_version);
                    }
                });
                if !self.installed_mod_profiles.is_empty() {
                    egui::ComboBox::from_id_salt("selected_mod_profile")
                        .selected_text(if self.selected_mod_profile.is_empty() { "Escolher perfil modificado".into() } else { self.selected_mod_profile.clone() })
                        .show_ui(ui, |ui| {
                            for profile in &self.installed_mod_profiles {
                                ui.selectable_value(&mut self.selected_mod_profile, profile.clone(), profile);
                            }
                        });
                } else {
                    ui.label("Ainda não há um perfil deste loader instalado para esta versão.");
                }
                let mod_play_label = if self.launching { "A PREPARAR O MINECRAFT COM MODS..." } else { "▶  JOGAR COM MODS" };
                if ui.add_enabled(
                    !self.launching && !self.selected_mod_profile.is_empty(),
                    egui::Button::new(egui::RichText::new(mod_play_label).size(20.0).strong())
                        .fill(egui::Color32::from_rgb(107, 75, 255))
                        .min_size(egui::vec2(ui.available_width(), 52.0))
                ).clicked() {
                    let username = self.settings.nickname.trim().to_string();
                    if username.len() < 3 || username.len() > 16
                        || !username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        self.status = "Escreve primeiro um nickname válido na aba Início (3 a 16 letras, números ou _).".into();
                    } else if let Err(error) = save_settings(&self.settings) {
                        self.status = format!("Não consegui guardar as definições: {error}");
                    } else {
                        let digest = format!("{:x}", md5::compute(format!("OfflinePlayer:{username}")));
                        let mut bytes = [0u8; 16];
                        for (i, chunk) in digest.as_bytes().as_chunks::<2>().0.iter().enumerate() {
                            bytes[i] = u8::from_str_radix(std::str::from_utf8(chunk).unwrap_or("00"), 16).unwrap_or(0);
                        }
                        bytes[6] = (bytes[6] & 0x0f) | 0x30;
                        bytes[8] = (bytes[8] & 0x3f) | 0x80;
                        let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
                        let uuid = format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32]);
                        let player = crate::java_launcher::PlayerAuth { username, uuid, access_token: "0".into() };
                        let profile = self.selected_mod_profile.clone();
                        let ram = self.settings.ram_gb;
                        let (sender, receiver) = mpsc::channel();
                        self.launch_receiver = Some(receiver);
                        self.launching = true;
                        self.status = format!("A preparar o perfil modificado {profile}...");
                        std::thread::spawn(move || {
                            let result = crate::java_launcher::launch_java(&profile, &player, ram)
                                .map(|_| format!("Minecraft com mods iniciado: {profile}. Registo: %APPDATA%\\GojoLauncher\\logs\\latest.log"));
                            let _ = sender.send(result);
                        });
                    }
                }
            });
            ui.add_space(10.0);
            ui.collapsing("Instaladores de loaders — Fabric / Forge / NeoForge / Quilt", |ui| {
                ui.label("Instala os loaders diretamente pelo Gojo. O instalador oficial é transferido automaticamente e o Java necessário também é instalado pelo launcher.");
                ui.label(format!("Versão selecionada: Minecraft {}", self.settings.java_version));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("↻ Ver todas as versões dos loaders").clicked() {
                        match crate::loader_manager::available_versions(&self.mod_loader, &self.mod_game_version) {
                            Ok(versions) => {
                                self.loader_versions = versions;
                                self.status = format!("{} versões de {} encontradas para Minecraft {}.", self.loader_versions.len(), self.mod_loader, self.mod_game_version);
                            }
                            Err(error) => { self.loader_versions.clear(); self.status = error; }
                        }
                    }
                    ui.label(format!("Loader selecionado: {}", self.mod_loader));
                });
                if !self.loader_versions.is_empty() {
                    ui.label(format!("Versões disponíveis ({}):", self.loader_versions.len()));
                    egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for version in &self.loader_versions {
                                ui.label(egui::RichText::new(version).small().color(egui::Color32::from_rgb(194, 180, 255)));
                            }
                        });
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in [("fabric", "Instalar Fabric"), ("forge", "Instalar Forge"), ("neoforge", "Instalar NeoForge"), ("quilt", "Instalar Quilt")] {
                        if ui.add_enabled(!self.loader_installing, egui::Button::new(format!("⬇ {label}"))).clicked() {
                            let loader = id.to_string();
                            let version = self.mod_game_version.clone();
                            let (sender, receiver) = mpsc::channel();
                            self.loader_install_receiver = Some(receiver);
                            self.loader_installing = true;
                            self.status = format!("A preparar o instalador {label} para Minecraft {version}...");
                            std::thread::spawn(move || {
                                let result = crate::loader_manager::install(&loader, &version);
                                let _ = sender.send(result);
                            });
                        }
                    }
                });
                if self.loader_installing {
                    ui.label("A transferir e instalar o loader... Não feches o Gojo.");
                }
            });
            ui.collapsing("Catálogo de mods — Modrinth", |ui| {
                ui.label("Escolhe Fabric, Forge, NeoForge ou Quilt. A pesquisa filtra os mods pelo loader selecionado e a instalação confirma também a versão do Minecraft.");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Minecraft:");
                    ui.label(&self.mod_game_version);
                    ui.label("Loader:");
                    egui::ComboBox::from_id_salt("mod_loader")
                        .selected_text(&self.mod_loader)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.mod_loader, "fabric".into(), "Fabric");
                            ui.selectable_value(&mut self.mod_loader, "forge".into(), "Forge");
                            ui.selectable_value(&mut self.mod_loader, "neoforge".into(), "NeoForge");
                            ui.selectable_value(&mut self.mod_loader, "quilt".into(), "Quilt");
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("＋ ADICIONAR OS MEUS MODS (.JAR)").clicked() {
                        self.status = match import_local_mods() {
                            Ok(message) => message,
                            Err(error) if error == "Seleção de mods cancelada." => "Seleção de mods cancelada.".into(),
                            Err(error) => format!("Erro ao adicionar mods: {error}"),
                        };
                    }
                    if ui.button("Abrir pasta mods").clicked() {
                        self.status = match minecraft_dir().map(|p| p.join("mods")).ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir a pasta mods.".to_string())) {
                            Ok(message) => message, Err(error) => error,
                        };
                    }
                });
                ui.label("Também podes importar ficheiros .jar que já tens no computador:");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.mod_query).hint_text("Pesquisar mods...").desired_width(ui.available_width() - 115.0));
                    if ui.add_enabled(!self.mod_busy && !self.mod_query.trim().is_empty(), egui::Button::new("Pesquisar")).clicked() {
                        let query = self.mod_query.trim().to_string();
                        let loader = self.mod_loader.clone();
                        self.mod_results.clear();
                        let (sender, receiver) = mpsc::channel();
                        self.mod_search_receiver = Some(receiver);
                        self.mod_busy = true;
                        self.status = "A pesquisar no catálogo Modrinth...".into();
                        std::thread::spawn(move || { let _ = sender.send(search_modrinth(&query, &loader)); });
                    }
                });
                if self.mod_busy { ui.label("A processar pedido..."); }
                let mod_results = self.mod_results.clone();
                for hit in mod_results.iter().take(20) {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.strong(&hit.title);
                            ui.label(egui::RichText::new(&hit.description).small().color(egui::Color32::LIGHT_GRAY));
                            ui.label(format!("{} downloads", hit.downloads));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add_enabled(!self.mod_busy, egui::Button::new("⬇ Instalar")).clicked() {
                                let project = hit.project_id.clone();
                                let version = self.mod_game_version.clone();
                                let loader = self.mod_loader.clone();
                                let (sender, receiver) = mpsc::channel();
                                self.mod_install_receiver = Some(receiver);
                                self.mod_busy = true;
                                self.status = format!("A instalar {}...", hit.title);
                                std::thread::spawn(move || { let _ = sender.send(install_modrinth_project(&project, &version, &loader)); });
                            }
                            if ui.small_button("Página").clicked() {
                                self.status = match open_url(&format!("https://modrinth.com/mod/{}", hit.slug)) { Ok(()) => format!("A abrir {} no Modrinth.", hit.title), Err(e) => e };
                            }
                        });
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Fabric Installer").clicked() { self.status = match open_url("https://fabricmc.net/use/installer/") { Ok(()) => "A abrir o instalador oficial do Fabric.".into(), Err(e) => e }; }
                    if ui.button("Forge Installer").clicked() { self.status = match open_url("https://files.minecraftforge.net/") { Ok(()) => "A abrir o instalador oficial do Forge.".into(), Err(e) => e }; }
                    if ui.button("Catálogo Modrinth no navegador").clicked() { self.status = match open_url("https://modrinth.com/mods") { Ok(()) => "A abrir o catálogo Modrinth.".into(), Err(e) => e }; }
                });
            });
            }
            ui.add_space(10.0);
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(24, 29, 42))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("ESTADO").strong().color(egui::Color32::from_rgb(169, 153, 255)));
                    ui.label(egui::RichText::new(&self.status).color(egui::Color32::from_rgb(210, 218, 235)));
                });
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.separator();
                ui.label("Gojo Launcher 0.6 • Instalação e diagnóstico Java");
                ui.label("Modo offline: não requer conta Microsoft; servidores premium podem exigir autenticação.");
            });
            }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 700.0]).with_min_inner_size([680.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("Launcher Gojo", options, Box::new(|_cc| Ok(Box::<GojoLauncher>::default())))
}
 -and
  $_.AppID -match 'MinecraftUWP|MinecraftWindows'
} | Select-Object -First 1
if ($a -and $a.AppID) {
  Start-Process ("shell:AppsFolder\" + $a.AppID)
  exit 0
}
exit 2
"#,
        };
        let output = Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
            .output()
            .map_err(|e| format!("Erro ao iniciar o PowerShell: {e}"))?;
        if output.status.success() {
            Ok(format!("A abrir {}...", edition.label()))
        } else {
            Err(format!("{} não foi encontrada. Confirma se está instalada e inicia-a uma vez pelo menu Iniciar.", edition.label()))
        }
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = edition; Err("A abertura automática está disponível apenas no Windows.".into()) }
}



fn detect_java() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let output = Command::new("cmd").creation_flags(0x08000000).args(["/C", "where java"]).output()
            .map_err(|e| format!("Não consegui verificar o Java: {e}"))?;
        if !output.status.success() { return Err("Java não encontrado. Instala o Java 21 e tenta novamente.".into()); }
        let path = String::from_utf8_lossy(&output.stdout).lines().next().unwrap_or("").trim().to_string();
        let version = Command::new("java").creation_flags(0x08000000).arg("-version").output()
            .map_err(|e| format!("Java encontrado, mas não iniciou: {e}"))?;
        let details = String::from_utf8_lossy(&version.stderr);
        let first = details.lines().next().unwrap_or("Java instalado");
        Ok(format!("{first} — {path}"))
    }
    #[cfg(not(target_os = "windows"))]
    { Err("A deteção automática está disponível apenas no Windows.".into()) }
}

fn open_minecraft_store() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").creation_flags(0x08000000).args(["/C", "start", "", "ms-windows-store://pdp/?ProductId=9PGW18NPBZV5"])
            .spawn().map_err(|e| e.to_string())?;
        Ok("A abrir a página oficial do Minecraft Launcher na Microsoft Store.".into())
    }
    #[cfg(not(target_os = "windows"))]
    { Err("Abre a Microsoft Store no Windows para instalar o Minecraft Launcher.".into()) }
}

fn minecraft_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join(".minecraft"))
}
fn open_folder(path: &PathBuf) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        fs::create_dir_all(path).map_err(|e| format!("Não consegui criar a pasta: {e}"))?;
        Command::new("explorer.exe").creation_flags(0x08000000).arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = path; Err("Esta função está disponível apenas no Windows.".into()) }
}
fn check_java_launcher() -> bool {
    #[cfg(target_os = "windows")]
    {
        let script = r#"
$paths = @(
  "$env:ProgramFiles(x86)\Minecraft Launcher\MinecraftLauncher.exe",
  "$env:ProgramFiles\Minecraft Launcher\MinecraftLauncher.exe",
  "$env:LOCALAPPDATA\Programs\Minecraft Launcher\MinecraftLauncher.exe"
)
foreach ($p in $paths) { if (Test-Path $p) { exit 0 } }
$a = Get-StartApps | Where-Object {
  $_.Name -match 'Minecraft.*Launcher|Launcher.*Minecraft' -or
  $_.AppID -match 'MinecraftLauncher|4297127D64EC6'
} | Select-Object -First 1
if ($a) { exit 0 } else { exit 1 }
"#;
        Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    { false }
}



fn fetch_all_versions() -> Result<Vec<String>, String> {
    let response = reqwest::blocking::get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .map_err(|e| format!("Falha ao consultar os servidores oficiais: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("O servidor de versões respondeu: {}", response.status()));
    }
    let manifest: VersionManifest = response.json().map_err(|e| format!("Manifesto inválido: {e}"))?;
    Ok(manifest.versions.into_iter().map(|v| v.id).collect())
}

fn fetch_versions(kind: &str) -> Result<Vec<String>, String> {
    let response = reqwest::blocking::get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .map_err(|e| format!("Falha ao consultar os servidores oficiais: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("O servidor de versões respondeu: {}", response.status()));
    }
    let manifest: VersionManifest = response.json().map_err(|e| format!("Manifesto inválido: {e}"))?;
    Ok(manifest.versions.into_iter()
        .filter(|v| v.kind == kind)
        .map(|v| v.id)
        .collect())
}

#[derive(Deserialize)]
struct ModrinthSearch {
    hits: Vec<ModrinthHit>,
}
#[derive(Clone, Deserialize)]
struct ModrinthHit {
    project_id: String,
    title: String,
    description: String,
    slug: String,
    downloads: u64,
}
#[derive(Deserialize)]
struct ModrinthFile {
    url: String,
    filename: String,
    primary: bool,
}
#[derive(Deserialize)]
struct ModrinthDependency {
    project_id: Option<String>,
    version_id: Option<String>,
    #[serde(default)]
    dependency_type: String,
}
#[derive(Deserialize)]
struct ModrinthVersion {
    #[serde(default)]
    version_number: String,
    #[serde(default)]
    dependencies: Vec<ModrinthDependency>,
    files: Vec<ModrinthFile>,
}

fn search_modrinth(query: &str, loader: &str) -> Result<Vec<ModrinthHit>, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("GojoLauncher/0.8 (https://github.com/luisotaviofermamdes-glitch/launcher-gojo)")
        .timeout(std::time::Duration::from_secs(30))
        .build().map_err(|e| e.to_string())?;
    let facets = format!(r#"[["project_type:mod"],["categories:{loader}"]]"#);
    let result = client.get("https://api.modrinth.com/v2/search")
        .query(&[("query", query), ("facets", facets.as_str()), ("limit", "20")])
        .send().and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Não consegui pesquisar no catálogo Modrinth: {e}"))?
        .json::<ModrinthSearch>()
        .map_err(|e| format!("Resposta inválida do catálogo: {e}"))?;
    Ok(result.hits)
}

fn install_modrinth_project(project_id: &str, game_version: &str, loader: &str) -> Result<String, String> {
    let base_game_version = minecraft_dir()
        .and_then(|root| fs::read_to_string(root.join("versions").join(game_version).join(format!("{game_version}.json")))
            .ok())
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .and_then(|meta| meta["inheritsFrom"].as_str().map(str::to_string))
        .unwrap_or_else(|| game_version.to_string());
    let client = reqwest::blocking::Client::builder()
        .user_agent("GojoLauncher/0.9 (https://github.com/luisotaviofermamdes-glitch/launcher-gojo)")
        .timeout(std::time::Duration::from_secs(180))
        .build().map_err(|e| e.to_string())?;
    let root = minecraft_dir().ok_or("APPDATA não encontrado.")?;
    let mods = root.join("mods");
    fs::create_dir_all(&mods).map_err(|e| format!("Não consegui criar a pasta mods: {e}"))?;
    let mut installed = std::collections::HashSet::new();
    let mut downloaded = Vec::new();
    install_modrinth_project_tree(
        &client, project_id, None, &base_game_version, loader, &mods,
        &mut installed, &mut downloaded, 0,
    )?;
    if downloaded.is_empty() {
        return Err("O Modrinth não disponibilizou ficheiros compatíveis para instalar.".into());
    }
    Ok(format!(
        "{} ficheiro(s) instalado(s), incluindo dependências obrigatórias: {}. Reinicia o Minecraft para carregar os mods.",
        downloaded.len(), downloaded.join(", ")
    ))
}

#[allow(clippy::too_many_arguments)]
fn install_modrinth_project_tree(
    client: &reqwest::blocking::Client,
    project_id: &str,
    pinned_version_id: Option<&str>,
    game_version: &str,
    loader: &str,
    mods_dir: &std::path::Path,
    installed: &mut std::collections::HashSet<String>,
    downloaded: &mut Vec<String>,
    depth: usize,
) -> Result<(), String> {
    if depth > 12 {
        return Err("A cadeia de dependências deste mod é demasiado profunda.".into());
    }
    if !installed.insert(project_id.to_string()) {
        return Ok(());
    }

    let versions_url = if let Some(version_id) = pinned_version_id {
        format!("https://api.modrinth.com/v2/version/{version_id}")
    } else {
        format!("https://api.modrinth.com/v2/project/{project_id}/version")
    };
    let mut request = client.get(versions_url);
    if pinned_version_id.is_none() {
        request = request.query(&[
            ("game_versions", format!(r#"[ "{game_version}" ]"#)),
            ("loaders", format!(r#"[ "{loader}" ]"#)),
        ]);
    }
    let response = request.send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Não consegui obter versões/dependências do mod {project_id}: {e}"))?;
    let version = if pinned_version_id.is_some() {
        response.json::<ModrinthVersion>()
            .map_err(|e| format!("Resposta de dependência inválida ({project_id}): {e}"))?
    } else {
        response.json::<Vec<ModrinthVersion>>()
            .map_err(|e| format!("Resposta de versões inválida ({project_id}): {e}"))?
            .into_iter().next()
            .ok_or_else(|| format!("Não existe versão compatível para a dependência {project_id} no Minecraft {game_version} ({loader})."))?
    };

    for dependency in &version.dependencies {
        if dependency.dependency_type != "required" {
            continue;
        }
        let dependency_project = dependency.project_id.as_deref();
        let dependency_version = dependency.version_id.as_deref();
        if let Some(dep_project_id) = dependency_project {
            install_modrinth_project_tree(
                client, dep_project_id, dependency_version, game_version, loader,
                mods_dir, installed, downloaded, depth + 1,
            )?;
        } else if let Some(dep_version_id) = dependency_version {
            let version_key = format!("version:{dep_version_id}");
            install_modrinth_project_tree(
                client, &version_key, Some(dep_version_id), game_version, loader,
                mods_dir, installed, downloaded, depth + 1,
            )?;
        }
    }

    let file = version.files.iter().find(|f| f.primary).or_else(|| version.files.first())
        .ok_or_else(|| format!("O mod {project_id} não disponibilizou um ficheiro para download."))?;
    let destination = mods_dir.join(&file.filename);
    let mut response = client.get(&file.url).send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|e| format!("Falha ao transferir {}: {e}", file.filename))?;
    let mut output = fs::File::create(&destination).map_err(|e| format!("Não consegui criar {}: {e}", file.filename))?;
    std::io::copy(&mut response, &mut output)
        .map_err(|e| format!("Download incompleto de {}: {e}", file.filename))?;
    downloaded.push(format!("{} ({})", file.filename, version.version_number));
    Ok(())
}

fn import_local_mods() -> Result<String, String> {
    let selected = rfd::FileDialog::new()
        .set_title("Escolher mods do Minecraft")
        .add_filter("Mods do Minecraft", &["jar"])
        .pick_files()
        .ok_or("Seleção de mods cancelada.")?;
    let mods_dir = minecraft_dir()
        .ok_or("Não encontrei a pasta APPDATA do Windows.")?
        .join("mods");
    fs::create_dir_all(&mods_dir)
        .map_err(|e| format!("Não consegui criar a pasta mods: {e}"))?;
    let mut installed = 0usize;
    let mut skipped = 0usize;
    for source in selected {
        let is_jar = source.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"));
        if !is_jar {
            skipped += 1;
            continue;
        }
        let name = source.file_name()
            .ok_or("Um dos ficheiros selecionados não tem nome válido.")?;
        let mut destination = mods_dir.join(name);
        if destination.exists() {
            let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("mod");
            let extension = source.extension().and_then(|s| s.to_str()).unwrap_or("jar");
            let mut suffix = 1u32;
            loop {
                destination = mods_dir.join(format!("{stem}-{suffix}.{extension}"));
                if !destination.exists() { break; }
                suffix += 1;
            }
        }
        fs::copy(&source, &destination)
            .map_err(|e| format!("Não consegui copiar {}: {e}", source.display()))?;
        installed += 1;
    }
    if installed == 0 {
        return Err("Nenhum ficheiro .jar válido foi selecionado.".into());
    }
    Ok(format!("{installed} mod(s) copiado(s) para .minecraft\\mods. Reinicia o Minecraft para os carregar.{}",
        if skipped > 0 { format!(" {skipped} ficheiro(s) ignorado(s).") } else { String::new() }))
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").creation_flags(0x08000000).args(["/C", "start", "", url]).spawn()
            .map(|_| ()).map_err(|e| format!("Não consegui abrir o navegador: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = url; Err("A abertura automática de links está configurada apenas para Windows.".into()) }
}

fn open_official_download() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").creation_flags(0x08000000).args(["/C", "start", "", "https://www.minecraft.net/download"]).spawn()
            .map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    { Err("Abre https://www.minecraft.net/download no navegador.".into()) }
}


fn installed_loader_profiles() -> Vec<String> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let versions_dir = PathBuf::from(appdata).join(".minecraft").join("versions");
    let Ok(entries) = fs::read_dir(versions_dir) else { return Vec::new() };
    let mut profiles = Vec::new();
    for entry in entries.flatten() {
        let id = entry.file_name().to_string_lossy().to_string();
        let is_loader = id.contains("fabric-loader") || id.contains("-forge-")
            || id.contains("neoforge-") || id.contains("quilt-loader");
        if !is_loader { continue; }
        let json_path = entry.path().join(format!("{id}.json"));
        let Ok(contents) = fs::read_to_string(json_path) else { continue };
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(&contents) else { continue };
        if meta["inheritsFrom"].as_str().is_some() { profiles.push(id); }
    }
    profiles.sort();
    profiles
}

fn installed_loader_profiles_for(game_version: &str, loader: &str) -> Vec<String> {
    let profiles = installed_loader_profiles();
    profiles.into_iter().filter(|id| {
        let path = minecraft_dir().map(|root| root.join("versions").join(id).join(format!("{id}.json")));
        let Some(path) = path else { return false };
        let Ok(contents) = fs::read_to_string(path) else { return false };
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(&contents) else { return false };
        let base_matches = meta["inheritsFrom"].as_str() == Some(game_version);
        let id_lower = id.to_ascii_lowercase();
        let loader_matches = match loader {
            "fabric" => id_lower.contains("fabric-loader"),
            "forge" => id_lower.contains("-forge-"),
            "neoforge" => id_lower.contains("neoforge-"),
            "quilt" => id_lower.contains("quilt-loader"),
            _ => false,
        };
        base_matches && loader_matches
    }).collect()
}

#[derive(Deserialize)]
struct VersionManifest { versions: Vec<VersionEntry> }
#[derive(Deserialize)]
struct VersionEntry { id: String, #[serde(rename = "type")] kind: String }

struct GojoLauncher {
    settings: Settings,
    status: String,
    available_versions: Vec<String>,
    launch_receiver: Option<Receiver<Result<String, String>>>,
    launching: bool,
    selected_java_major: u64,
    java_install_receiver: Option<Receiver<Result<String, String>>>,
    java_installing: bool,
    version_filter: String,
    mod_query: String,
    mod_loader: String,
    mod_results: Vec<ModrinthHit>,
    mod_search_receiver: Option<Receiver<Result<Vec<ModrinthHit>, String>>>,
    mod_install_receiver: Option<Receiver<Result<String, String>>>,
    mod_busy: bool,
    loader_install_receiver: Option<Receiver<Result<String, String>>>,
    loader_installing: bool,
    active_tab: String,
    loader_versions: Vec<String>,
    mod_game_versions: Vec<String>,
    mod_game_version: String,
    mod_version_filter: String,
    installed_mod_profiles: Vec<String>,
    selected_mod_profile: String,
}

impl Default for GojoLauncher {
    fn default() -> Self { Self { settings: load_settings(), status: "Escolhe uma edição para começar.".into(), available_versions: vec!["1.21.11".into()], launch_receiver: None, launching: false, selected_java_major: 21, java_install_receiver: None, java_installing: false, version_filter: "release".into(), mod_query: String::new(), mod_loader: "fabric".into(), mod_results: Vec::new(), mod_search_receiver: None, mod_install_receiver: None, mod_busy: false, loader_install_receiver: None, loader_installing: false, active_tab: "home".into(), loader_versions: Vec::new(), mod_game_versions: vec!["1.21.11".into()], mod_game_version: "1.21.11".into(), mod_version_filter: "all".into(), installed_mod_profiles: installed_loader_profiles(), selected_mod_profile: String::new() } }
}

impl eframe::App for GojoLauncher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let java_install_result = self.java_install_receiver.as_ref().map(|receiver| receiver.try_recv());
        match java_install_result {
            Some(Ok(result)) => {
                self.status = match result { Ok(message) => message, Err(error) => format!("Erro ao instalar Java: {error}") };
                self.java_installing = false;
                self.java_install_receiver = None;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "A instalação do Java terminou inesperadamente.".into();
                self.java_installing = false;
                self.java_install_receiver = None;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let mod_search_result = self.mod_search_receiver.as_ref().map(|receiver| receiver.try_recv());
        match mod_search_result {
            Some(Ok(result)) => {
                match result {
                    Ok(hits) => { self.mod_results = hits; self.status = format!("Catálogo carregado: {} mods encontrados.", self.mod_results.len()); }
                    Err(error) => self.status = error,
                }
                self.mod_search_receiver = None;
                self.mod_busy = false;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "A pesquisa de mods terminou inesperadamente.".into();
                self.mod_search_receiver = None;
                self.mod_busy = false;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let mod_install_result = self.mod_install_receiver.as_ref().map(|receiver| receiver.try_recv());
        match mod_install_result {
            Some(Ok(result)) => {
                self.status = result.unwrap_or_else(|error| format!("Erro ao instalar mod: {error}"));
                self.mod_install_receiver = None;
                self.mod_busy = false;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "A instalação do mod terminou inesperadamente.".into();
                self.mod_install_receiver = None;
                self.mod_busy = false;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let loader_install_result = self.loader_install_receiver.as_ref().map(|receiver| receiver.try_recv());
        match loader_install_result {
            Some(Ok(result)) => {
                match result {
                    Ok(message) => {
                        self.status = message;
                        self.installed_mod_profiles = installed_loader_profiles_for(&self.mod_game_version, &self.mod_loader);
                        if !self.installed_mod_profiles.contains(&self.selected_mod_profile) {
                            self.selected_mod_profile = self.installed_mod_profiles.first().cloned().unwrap_or_default();
                        }
                    }
                    Err(error) => self.status = format!("Erro ao instalar loader: {error}"),
                }
                self.loader_install_receiver = None;
                self.loader_installing = false;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "A instalação do loader terminou inesperadamente.".into();
                self.loader_install_receiver = None;
                self.loader_installing = false;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let launch_result = self.launch_receiver.as_ref().map(|receiver| receiver.try_recv());
        match launch_result {
            Some(Ok(result)) => {
                self.status = match result {
                    Ok(message) => message,
                    Err(error) => format!("Não foi possível iniciar o jogo: {error}"),
                };
                self.launching = false;
                self.launch_receiver = None;
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.status = "O processo de preparação do Minecraft terminou inesperadamente.".into();
                self.launching = false;
                self.launch_receiver = None;
            }
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
        }
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(107, 75, 255);
        style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(70, 56, 112);
        style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(38, 32, 55);
        style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(16, 13, 27);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(9);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(9);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(9);
        style.visuals.panel_fill = egui::Color32::from_rgb(10, 9, 25);
        style.visuals.window_fill = egui::Color32::from_rgb(20, 17, 29);
        style.spacing.item_spacing = egui::vec2(12.0, 11.0);
        style.spacing.button_padding = egui::vec2(15.0, 11.0);
        style.spacing.interact_size.y = 38.0;
        style.visuals.selection.bg_fill = egui::Color32::from_rgb(65, 92, 170);
        ctx.set_style(style);

        egui::TopBottomPanel::top("gojo_header").show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(20, 17, 29))
                .inner_margin(egui::Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading(egui::RichText::new("GOJO").size(25.0).strong().color(egui::Color32::from_rgb(169, 153, 255)));
                        ui.label(egui::RichText::new("LAUNCHER").size(10.0).strong().color(egui::Color32::from_rgb(190, 182, 215)));
                        ui.separator();
                        if ui.selectable_label(self.settings.edition == Edition::Java, "☕ Java").clicked() {
                            self.settings.edition = Edition::Java;
                            self.status = "Minecraft Java selecionado.".into();
                        }
                        if ui.selectable_label(self.settings.edition == Edition::Bedrock, "▣ Bedrock").clicked() {
                            self.settings.edition = Edition::Bedrock;
                            self.status = "Minecraft Bedrock selecionado.".into();
                        }
                        ui.separator();
                        if ui.button("📁 .minecraft").clicked() {
                            self.status = match minecraft_dir().ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir .minecraft.".to_string())) {
                                Ok(message) => message,
                                Err(error) => error,
                            };
                        }
                        if ui.button("🌐 Site oficial").clicked() {
                            self.status = match open_official_download() {
                                Ok(()) => "A abrir a página oficial.".into(),
                                Err(error) => error,
                            };
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new("MODO OFFLINE").size(10.0).color(egui::Color32::from_rgb(160, 153, 180)));
                        });
                    });
                });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.selectable_label(self.active_tab == "home", "⌂ Início").clicked() { self.active_tab = "home".into(); }
                if ui.selectable_label(self.active_tab == "mods", "▦ Mods").clicked() { self.active_tab = "mods".into(); }
            });
            ui.separator();
            if self.active_tab == "home" {
            ui.add_space(10.0);
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(24, 31, 49))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(62, 79, 119)))
                .corner_radius(egui::CornerRadius::same(16))
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.heading(egui::RichText::new("GOJO").size(38.0).strong().color(egui::Color32::from_rgb(169, 153, 255)));
                        ui.label(egui::RichText::new("MINECRAFT LAUNCHER").size(13.0).strong().color(egui::Color32::from_rgb(180, 192, 220)));
                        ui.label(egui::RichText::new("O teu jogo. As tuas versões. O teu perfil.").color(egui::Color32::LIGHT_GRAY));
                    });
                });
            ui.add_space(14.0);
            ui.columns(2, |columns| {
                let java_selected = self.settings.edition == Edition::Java;
                if columns[0].add_sized(
                    [columns[0].available_width(), 44.0],
                    egui::Button::new(egui::RichText::new("☕  JAVA EDITION").strong())
                        .fill(if java_selected { egui::Color32::from_rgb(107, 75, 255) } else { egui::Color32::from_rgb(30, 36, 51) })
                ).clicked() {
                    self.settings.edition = Edition::Java;
                    self.status.clear();
                }
                if columns[1].add_sized(
                    [columns[1].available_width(), 44.0],
                    egui::Button::new(egui::RichText::new("🟩  BEDROCK EDITION").strong())
                        .fill(if !java_selected { egui::Color32::from_rgb(55, 132, 95) } else { egui::Color32::from_rgb(30, 36, 51) })
                ).clicked() {
                    self.settings.edition = Edition::Bedrock;
                    self.status.clear();
                }
            });
            ui.add_space(12.0);
            ui.group(|ui| {
                ui.heading(self.settings.edition.label());
                ui.label("Perfil local (não é uma conta Microsoft)");
                ui.horizontal(|ui| {
                    ui.label("Nickname:");
                    ui.text_edit_singleline(&mut self.settings.nickname);
                    if ui.button("Guardar perfil").clicked() {
                        let name = self.settings.nickname.trim().to_string();
                        if !name.is_empty() && !self.settings.profiles.iter().any(|p| p.eq_ignore_ascii_case(&name)) {
                            self.settings.profiles.push(name);
                            self.status = "Perfil local adicionado.".into();
                        } else if name.is_empty() {
                            self.status = "Escreve um nickname antes de guardar.".into();
                        } else {
                            self.status = "Esse perfil já existe.".into();
                        }
                    }
                });
                if !self.settings.profiles.is_empty() {
                    let mut selected = self.settings.profiles.iter().position(|p| p == &self.settings.nickname).unwrap_or(0);
                    egui::ComboBox::from_id_salt("saved_profiles")
                        .selected_text(format!("Perfis guardados: {}", self.settings.profiles.get(selected).cloned().unwrap_or_default()))
                        .show_ui(ui, |ui| {
                            for (i, profile) in self.settings.profiles.iter().enumerate() {
                                ui.selectable_value(&mut selected, i, profile);
                            }
                        });
                    if let Some(profile) = self.settings.profiles.get(selected) {
                        self.settings.nickname = profile.clone();
                    }
                    if ui.button("Apagar perfil selecionado").clicked() && selected < self.settings.profiles.len() {
                        self.settings.profiles.remove(selected);
                        self.status = "Perfil removido da lista local.".into();
                    }
                }
                if self.settings.edition == Edition::Java {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label("Modo offline: não precisas de iniciar sessão com Microsoft.");
                    ui.separator();
                    ui.label("Tipo de versão do Minecraft");
                    egui::ComboBox::from_id_salt("version_filter")
                        .selected_text(match self.version_filter.as_str() { "snapshot" => "Apenas Snapshot", "old_beta" => "Apenas Beta", "old_alpha" => "Apenas Alpha", _ => "Apenas Release" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.version_filter, "release".into(), "Release (estáveis)");
                            ui.selectable_value(&mut self.version_filter, "snapshot".into(), "Snapshot");
                            ui.selectable_value(&mut self.version_filter, "old_beta".into(), "Beta");
                            ui.selectable_value(&mut self.version_filter, "old_alpha".into(), "Alpha");
                        });
                    if ui.button("↻ Carregar versões deste tipo").clicked() {
                        match fetch_versions(&self.version_filter) {
                            Ok(versions) => {
                                self.available_versions = versions;
                                if !self.available_versions.contains(&self.settings.java_version) {
                                    if let Some(first) = self.available_versions.first() { self.settings.java_version = first.clone(); }
                                }
                                self.status = format!("{} versões carregadas.", self.available_versions.len());
                            }
                            Err(e) => self.status = e,
                        }
                    }
                    egui::ComboBox::from_id_salt("java_version")
                        .selected_text(&self.settings.java_version)
                        .show_ui(ui, |ui| {
                            for v in &self.available_versions {
                                ui.selectable_value(&mut self.settings.java_version, v.clone(), v);
                            }
                        });
                    ui.add_space(8.0);
                    ui.label("Memória máxima desejada para Java");
                    ui.add(egui::Slider::new(&mut self.settings.ram_gb, 1..=4).suffix(" GB"));
                    ui.label("Em computadores com 4 GB de RAM, recomenda-se deixar 2 GB para o Minecraft.");
                    if ui.button("⚡ APLICAR OTIMIZAÇÃO DE DESEMPENHO").clicked() {
                        self.status = match apply_performance_preset() {
                            Ok(message) => message,
                            Err(error) => error,
                        };
                    }
                } else {
                    ui.label("O Bedrock é iniciado pela aplicação oficial instalada no Windows.");
                }
            });
            ui.add_space(12.0);
            ui.add_space(8.0);
            let play_label = if self.launching { "A PREPARAR O MINECRAFT..." } else { "▶  JOGAR" };
            if ui.add_enabled(
                !self.launching,
                egui::Button::new(egui::RichText::new(play_label).size(21.0).strong())
                    .fill(egui::Color32::from_rgb(67, 94, 164))
                    .min_size(egui::vec2(ui.available_width(), 54.0))
            ).clicked() {
                match self.settings.edition {
                    Edition::Bedrock => {
                        self.status = match launch_edition(Edition::Bedrock) { Ok(m) => m, Err(e) => e };
                    }
                    Edition::Java => {
                        let username = self.settings.nickname.trim().to_string();
                        if username.len() < 3 || username.len() > 16
                            || !username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                        {
                            self.status = "Escreve um nickname válido (3 a 16 letras, números ou _).".into();
                        } else {
                            match save_settings(&self.settings) {
                                Err(error) => self.status = format!("Não consegui guardar as definições: {error}"),
                                Ok(()) => {
                                    let digest = format!("{:x}", md5::compute(format!("OfflinePlayer:{username}")));
                                    let mut bytes = [0u8; 16];
                                    for (i, chunk) in digest.as_bytes().as_chunks::<2>().0.iter().enumerate() {
                                        bytes[i] = u8::from_str_radix(std::str::from_utf8(chunk).unwrap_or("00"), 16).unwrap_or(0);
                                    }
                                    bytes[6] = (bytes[6] & 0x0f) | 0x30;
                                    bytes[8] = (bytes[8] & 0x3f) | 0x80;
                                    let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
                                    let uuid = format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32]);
                                    let player = crate::java_launcher::PlayerAuth { username, uuid, access_token: "0".into() };
                                    let version = self.settings.java_version.clone();
                                    let ram = self.settings.ram_gb;
                                    let (sender, receiver) = mpsc::channel();
                                    self.launch_receiver = Some(receiver);
                                    self.launching = true;
                                    self.status = format!("A preparar Minecraft {version}. A transferir/verificar ficheiros; isto pode demorar na primeira vez...");
                                    // Downloads and startup run off the UI thread so the window stays responsive.
                                    std::thread::spawn(move || {
                                        let result = crate::java_launcher::launch_java(&version, &player, ram)
                                            .map(|_| format!("Minecraft Java {version} iniciado em modo offline. Registo: %APPDATA%\\GojoLauncher\\logs\\latest.log"));
                                        let _ = sender.send(result);
                                    });
                                }
                            }
                        }
                    }
                }
            ui.add_space(12.0);
            if self.settings.edition == Edition::Java
                && ui.button("⬇  INSTALAR VERSÃO JAVA COMPLETA").clicked()
            {
                let version = self.settings.java_version.clone();
                self.status = match crate::installer::install_complete_java_version(&version) {
                    Ok(path) => format!("Minecraft Java {version} instalado. Client: {}", path.display()),
                    Err(e) => format!("Erro na instalação: {e}"),
                };
            }
            ui.horizontal(|ui| {
                if ui.button("Guardar perfil e definições").clicked() {
                    self.status = match save_settings(&self.settings) {
                        Ok(()) => "Perfil e definições guardados neste computador.".into(),
                        Err(e) => format!("Erro ao guardar: {e}"),
                    };
                }
                if ui.button("Página oficial de download").clicked() {
                    self.status = match open_official_download() {
                        Ok(()) => "A abrir a página oficial de download.".into(),
                        Err(e) => e,
                    };
                }
            });
            ui.add_space(12.0);
            ui.collapsing("Instalação e diagnóstico (Java)", |ui| {
                ui.label("O Gojo precisa de Java compatível. O modo offline não exige conta Microsoft.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Verificar Java instalado").clicked() {
                        self.status = match detect_java() { Ok(v) => format!("Java OK: {v}"), Err(e) => e };
                    }
                    ui.label("Versão Java:");
                    egui::ComboBox::from_id_salt("gojo_java_major")
                        .selected_text(format!("Java {}", self.selected_java_major))
                        .show_ui(ui, |ui| {
                            for major in 8..=27 {
                                ui.selectable_value(&mut self.selected_java_major, major, format!("Java {major}"));
                            }
                        });
                    let installed = crate::java_launcher::installed_java_majors();
                    if installed.is_empty() {
                        ui.label("Runtimes geridos pelo Gojo: nenhum instalado.");
                    } else {
                        ui.label(format!("Java instalado pelo Gojo: {}", installed.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")));
                    }
                    if ui.add_enabled(!self.java_installing, egui::Button::new(if self.java_installing { "A INSTALAR JAVA..." } else { "⬇  INSTALAR JAVA SELECIONADO" })).clicked() {
                        let major = self.selected_java_major;
                        let (sender, receiver) = mpsc::channel();
                        self.java_install_receiver = Some(receiver);
                        self.java_installing = true;
                        self.status = format!("A transferir e instalar Java {major} dentro do Gojo...");
                        std::thread::spawn(move || {
                            let result = crate::java_launcher::install_java_major(major)
                                .map(|path| format!("Java {major} instalado no Gojo: {}", path.display()));
                            let _ = sender.send(result);
                        });
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Instalar Minecraft Launcher").clicked() {
                        self.status = match open_minecraft_store() { Ok(v) => v, Err(e) => e };
                    }
                    if ui.button("Abrir página oficial").clicked() {
                        self.status = match open_url("https://www.minecraft.net/download") { Ok(()) => "A abrir o download oficial.".into(), Err(e) => e };
                    }
                });
                if ui.button("Abrir gestão de conta Microsoft/Minecraft").clicked() {
                    self.status = match open_url("https://www.minecraft.net/msaprofile") {
                        Ok(()) => "A abrir a gestão oficial da conta. O login é feito pela Microsoft.".into(),
                        Err(e) => e,
                    };
                }
                ui.label("O modo offline permite jogar sem conta. Servidores premium podem exigir autenticação.");
            });
            ui.collapsing("Ferramentas e pastas do Minecraft Java", |ui| {
                ui.label(if check_java_launcher() { "Launcher Java encontrado no menu Iniciar." } else { "Launcher Java não encontrado no menu Iniciar." });
                if ui.button("Abrir pasta .minecraft").clicked() {
                    self.status = match minecraft_dir().ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir .minecraft.".to_string())) {
                        Ok(m) => m, Err(e) => e,
                    };
                }
                if ui.button("＋ Adicionar os meus mods (.jar)").clicked() {
                    self.status = match import_local_mods() {
                        Ok(message) => message,
                        Err(error) if error == "Seleção de mods cancelada." => "Seleção de mods cancelada.".into(),
                        Err(error) => format!("Erro ao adicionar mods: {error}"),
                    };
                }
                if ui.button("Abrir pasta mods").clicked() {
                    self.status = match minecraft_dir().map(|p| p.join("mods")).ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir a pasta mods.".to_string())) {
                        Ok(m) => m, Err(e) => e,
                    };
                }
                if ui.button("Abrir pasta resourcepacks").clicked() {
                    self.status = match minecraft_dir().map(|p| p.join("resourcepacks")).ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir resourcepacks.".to_string())) {
                        Ok(m) => m, Err(e) => e,
                    };
                }
                if ui.button("Abrir pasta saves").clicked() {
                    self.status = match minecraft_dir().map(|p| p.join("saves")).ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir saves.".to_string())) {
                        Ok(m) => m, Err(e) => e,
                    };
                }
            });
            ui.add_space(10.0);
            } else {
            ui.group(|ui| {
                ui.heading("JOGAR COM MODS");
                ui.label("Seleciona a versão do Minecraft, instala o loader e escolhe o perfil modificado para iniciar.");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Tipo de versão:");
                    egui::ComboBox::from_id_salt("mod_version_filter")
                        .selected_text(match self.mod_version_filter.as_str() {
                            "release" => "Release",
                            "snapshot" => "Snapshot",
                            "old_beta" => "Beta",
                            "old_alpha" => "Alpha",
                            _ => "Todas as versões",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.mod_version_filter, "all".into(), "Todas as versões");
                            ui.selectable_value(&mut self.mod_version_filter, "release".into(), "Release");
                            ui.selectable_value(&mut self.mod_version_filter, "snapshot".into(), "Snapshot");
                            ui.selectable_value(&mut self.mod_version_filter, "old_beta".into(), "Beta");
                            ui.selectable_value(&mut self.mod_version_filter, "old_alpha".into(), "Alpha");
                        });
                    if ui.button("↻ Carregar versões").clicked() {
                        let result = if self.mod_version_filter == "all" {
                            fetch_all_versions()
                        } else {
                            fetch_versions(&self.mod_version_filter)
                        };
                        match result {
                            Ok(versions) => {
                                self.mod_game_versions = versions;
                                if !self.mod_game_versions.contains(&self.mod_game_version) {
                                    if let Some(first) = self.mod_game_versions.first() {
                                        self.mod_game_version = first.clone();
                                    }
                                }
                                self.status = format!("{} versões do Minecraft carregadas para Mods.", self.mod_game_versions.len());
                            }
                            Err(error) => self.status = error,
                        }
                    }
                });
                egui::ComboBox::from_id_salt("mod_game_version")
                    .selected_text(&self.mod_game_version)
                    .show_ui(ui, |ui| {
                        for version in &self.mod_game_versions {
                            ui.selectable_value(&mut self.mod_game_version, version.clone(), version);
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Loader:");
                    egui::ComboBox::from_id_salt("mod_loader")
                        .selected_text(&self.mod_loader)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.mod_loader, "fabric".into(), "Fabric");
                            ui.selectable_value(&mut self.mod_loader, "forge".into(), "Forge");
                            ui.selectable_value(&mut self.mod_loader, "neoforge".into(), "NeoForge");
                            ui.selectable_value(&mut self.mod_loader, "quilt".into(), "Quilt");
                        });
                    if ui.button("↻ Atualizar perfis instalados").clicked() {
                        self.installed_mod_profiles = installed_loader_profiles_for(&self.mod_game_version, &self.mod_loader);
                        if !self.installed_mod_profiles.contains(&self.selected_mod_profile) {
                            self.selected_mod_profile = self.installed_mod_profiles.first().cloned().unwrap_or_default();
                        }
                        self.status = format!("{} perfil(is) {} encontrado(s) para Minecraft {}.", self.installed_mod_profiles.len(), self.mod_loader, self.mod_game_version);
                    }
                });
                if !self.installed_mod_profiles.is_empty() {
                    egui::ComboBox::from_id_salt("selected_mod_profile")
                        .selected_text(if self.selected_mod_profile.is_empty() { "Escolher perfil modificado".into() } else { self.selected_mod_profile.clone() })
                        .show_ui(ui, |ui| {
                            for profile in &self.installed_mod_profiles {
                                ui.selectable_value(&mut self.selected_mod_profile, profile.clone(), profile);
                            }
                        });
                } else {
                    ui.label("Ainda não há um perfil deste loader instalado para esta versão.");
                }
                let mod_play_label = if self.launching { "A PREPARAR O MINECRAFT COM MODS..." } else { "▶  JOGAR COM MODS" };
                if ui.add_enabled(
                    !self.launching && !self.selected_mod_profile.is_empty(),
                    egui::Button::new(egui::RichText::new(mod_play_label).size(20.0).strong())
                        .fill(egui::Color32::from_rgb(107, 75, 255))
                        .min_size(egui::vec2(ui.available_width(), 52.0))
                ).clicked() {
                    let username = self.settings.nickname.trim().to_string();
                    if username.len() < 3 || username.len() > 16
                        || !username.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        self.status = "Escreve primeiro um nickname válido na aba Início (3 a 16 letras, números ou _).".into();
                    } else if let Err(error) = save_settings(&self.settings) {
                        self.status = format!("Não consegui guardar as definições: {error}");
                    } else {
                        let digest = format!("{:x}", md5::compute(format!("OfflinePlayer:{username}")));
                        let mut bytes = [0u8; 16];
                        for (i, chunk) in digest.as_bytes().as_chunks::<2>().0.iter().enumerate() {
                            bytes[i] = u8::from_str_radix(std::str::from_utf8(chunk).unwrap_or("00"), 16).unwrap_or(0);
                        }
                        bytes[6] = (bytes[6] & 0x0f) | 0x30;
                        bytes[8] = (bytes[8] & 0x3f) | 0x80;
                        let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
                        let uuid = format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32]);
                        let player = crate::java_launcher::PlayerAuth { username, uuid, access_token: "0".into() };
                        let profile = self.selected_mod_profile.clone();
                        let ram = self.settings.ram_gb;
                        let (sender, receiver) = mpsc::channel();
                        self.launch_receiver = Some(receiver);
                        self.launching = true;
                        self.status = format!("A preparar o perfil modificado {profile}...");
                        std::thread::spawn(move || {
                            let result = crate::java_launcher::launch_java(&profile, &player, ram)
                                .map(|_| format!("Minecraft com mods iniciado: {profile}. Registo: %APPDATA%\\GojoLauncher\\logs\\latest.log"));
                            let _ = sender.send(result);
                        });
                    }
                }
            });
            ui.add_space(10.0);
            ui.collapsing("Instaladores de loaders — Fabric / Forge / NeoForge / Quilt", |ui| {
                ui.label("Instala os loaders diretamente pelo Gojo. O instalador oficial é transferido automaticamente e o Java necessário também é instalado pelo launcher.");
                ui.label(format!("Versão selecionada: Minecraft {}", self.settings.java_version));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("↻ Ver todas as versões dos loaders").clicked() {
                        match crate::loader_manager::available_versions(&self.mod_loader, &self.mod_game_version) {
                            Ok(versions) => {
                                self.loader_versions = versions;
                                self.status = format!("{} versões de {} encontradas para Minecraft {}.", self.loader_versions.len(), self.mod_loader, self.mod_game_version);
                            }
                            Err(error) => { self.loader_versions.clear(); self.status = error; }
                        }
                    }
                    ui.label(format!("Loader selecionado: {}", self.mod_loader));
                });
                if !self.loader_versions.is_empty() {
                    ui.label(format!("Versões disponíveis ({}):", self.loader_versions.len()));
                    egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for version in &self.loader_versions {
                                ui.label(egui::RichText::new(version).small().color(egui::Color32::from_rgb(194, 180, 255)));
                            }
                        });
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    for (id, label) in [("fabric", "Instalar Fabric"), ("forge", "Instalar Forge"), ("neoforge", "Instalar NeoForge"), ("quilt", "Instalar Quilt")] {
                        if ui.add_enabled(!self.loader_installing, egui::Button::new(format!("⬇ {label}"))).clicked() {
                            let loader = id.to_string();
                            let version = self.mod_game_version.clone();
                            let (sender, receiver) = mpsc::channel();
                            self.loader_install_receiver = Some(receiver);
                            self.loader_installing = true;
                            self.status = format!("A preparar o instalador {label} para Minecraft {version}...");
                            std::thread::spawn(move || {
                                let result = crate::loader_manager::install(&loader, &version);
                                let _ = sender.send(result);
                            });
                        }
                    }
                });
                if self.loader_installing {
                    ui.label("A transferir e instalar o loader... Não feches o Gojo.");
                }
            });
            ui.collapsing("Catálogo de mods — Modrinth", |ui| {
                ui.label("Escolhe Fabric, Forge, NeoForge ou Quilt. A pesquisa filtra os mods pelo loader selecionado e a instalação confirma também a versão do Minecraft.");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Minecraft:");
                    ui.label(&self.mod_game_version);
                    ui.label("Loader:");
                    egui::ComboBox::from_id_salt("mod_loader")
                        .selected_text(&self.mod_loader)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.mod_loader, "fabric".into(), "Fabric");
                            ui.selectable_value(&mut self.mod_loader, "forge".into(), "Forge");
                            ui.selectable_value(&mut self.mod_loader, "neoforge".into(), "NeoForge");
                            ui.selectable_value(&mut self.mod_loader, "quilt".into(), "Quilt");
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("＋ ADICIONAR OS MEUS MODS (.JAR)").clicked() {
                        self.status = match import_local_mods() {
                            Ok(message) => message,
                            Err(error) if error == "Seleção de mods cancelada." => "Seleção de mods cancelada.".into(),
                            Err(error) => format!("Erro ao adicionar mods: {error}"),
                        };
                    }
                    if ui.button("Abrir pasta mods").clicked() {
                        self.status = match minecraft_dir().map(|p| p.join("mods")).ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir a pasta mods.".to_string())) {
                            Ok(message) => message, Err(error) => error,
                        };
                    }
                });
                ui.label("Também podes importar ficheiros .jar que já tens no computador:");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.mod_query).hint_text("Pesquisar mods...").desired_width(ui.available_width() - 115.0));
                    if ui.add_enabled(!self.mod_busy && !self.mod_query.trim().is_empty(), egui::Button::new("Pesquisar")).clicked() {
                        let query = self.mod_query.trim().to_string();
                        let loader = self.mod_loader.clone();
                        self.mod_results.clear();
                        let (sender, receiver) = mpsc::channel();
                        self.mod_search_receiver = Some(receiver);
                        self.mod_busy = true;
                        self.status = "A pesquisar no catálogo Modrinth...".into();
                        std::thread::spawn(move || { let _ = sender.send(search_modrinth(&query, &loader)); });
                    }
                });
                if self.mod_busy { ui.label("A processar pedido..."); }
                let mod_results = self.mod_results.clone();
                for hit in mod_results.iter().take(20) {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.strong(&hit.title);
                            ui.label(egui::RichText::new(&hit.description).small().color(egui::Color32::LIGHT_GRAY));
                            ui.label(format!("{} downloads", hit.downloads));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add_enabled(!self.mod_busy, egui::Button::new("⬇ Instalar")).clicked() {
                                let project = hit.project_id.clone();
                                let version = self.mod_game_version.clone();
                                let loader = self.mod_loader.clone();
                                let (sender, receiver) = mpsc::channel();
                                self.mod_install_receiver = Some(receiver);
                                self.mod_busy = true;
                                self.status = format!("A instalar {}...", hit.title);
                                std::thread::spawn(move || { let _ = sender.send(install_modrinth_project(&project, &version, &loader)); });
                            }
                            if ui.small_button("Página").clicked() {
                                self.status = match open_url(&format!("https://modrinth.com/mod/{}", hit.slug)) { Ok(()) => format!("A abrir {} no Modrinth.", hit.title), Err(e) => e };
                            }
                        });
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Fabric Installer").clicked() { self.status = match open_url("https://fabricmc.net/use/installer/") { Ok(()) => "A abrir o instalador oficial do Fabric.".into(), Err(e) => e }; }
                    if ui.button("Forge Installer").clicked() { self.status = match open_url("https://files.minecraftforge.net/") { Ok(()) => "A abrir o instalador oficial do Forge.".into(), Err(e) => e }; }
                    if ui.button("Catálogo Modrinth no navegador").clicked() { self.status = match open_url("https://modrinth.com/mods") { Ok(()) => "A abrir o catálogo Modrinth.".into(), Err(e) => e }; }
                });
            });
            }
            ui.add_space(10.0);
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(24, 29, 42))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("ESTADO").strong().color(egui::Color32::from_rgb(169, 153, 255)));
                    ui.label(egui::RichText::new(&self.status).color(egui::Color32::from_rgb(210, 218, 235)));
                });
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.separator();
                ui.label("Gojo Launcher 0.6 • Instalação e diagnóstico Java");
                ui.label("Modo offline: não requer conta Microsoft; servidores premium podem exigir autenticação.");
            });
            }
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 700.0]).with_min_inner_size([680.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("Launcher Gojo", options, Box::new(|_cc| Ok(Box::<GojoLauncher>::default())))
}
