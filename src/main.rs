pub mod microsoft_auth;
pub mod version_manager;
pub mod library_assets;
pub mod java_launcher;
pub mod installer;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, process::Command};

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
    #[cfg(target_os = "windows")]
    fn app_name(self) -> &'static str {
        match self { Self::Java => "Minecraft Launcher", Self::Bedrock => "Minecraft for Windows" }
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
$a = Get-StartApps | Where-Object {
  $_.Name -match 'Minecraft for Windows|Minecraft' -or
  $_.AppID -match 'Minecraft'
} | Select-Object -First 1
if ($a -and $a.AppID) {
  Start-Process ("shell:AppsFolder\" + $a.AppID)
  exit 0
}
exit 2
"#,
        };
        let output = Command::new("powershell.exe")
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
        let output = Command::new("cmd").args(["/C", "where java"]).output()
            .map_err(|e| format!("Não consegui verificar o Java: {e}"))?;
        if !output.status.success() { return Err("Java não encontrado. Instala o Java 21 e tenta novamente.".into()); }
        let path = String::from_utf8_lossy(&output.stdout).lines().next().unwrap_or("").trim().to_string();
        let version = Command::new("java").arg("-version").output()
            .map_err(|e| format!("Java encontrado, mas não iniciou: {e}"))?;
        let details = String::from_utf8_lossy(&version.stderr);
        let first = details.lines().next().unwrap_or("Java instalado");
        Ok(format!("{first} — {path}"))
    }
    #[cfg(not(target_os = "windows"))]
    { Err("A deteção automática está disponível apenas no Windows.".into()) }
}

fn install_java_runtime() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let winget = Command::new("winget").args(["--version"]).output()
            .map_err(|_| "O winget não está disponível. Atualiza o Instalador de Aplicações na Microsoft Store.".to_string())?;
        if !winget.status.success() { return Err("O winget não está disponível neste Windows.".into()); }
        Command::new("winget")
            .args(["install", "--id", "EclipseAdoptium.Temurin.21.JRE", "--exact", "--scope", "user", "--accept-package-agreements", "--accept-source-agreements"])
            .spawn()
            .map_err(|e| format!("Não consegui iniciar a instalação do Java 21: {e}"))?;
        Ok("Instalador do Java 21 iniciado. Aguarda a conclusão e reinicia o Gojo Launcher.".into())
    }
    #[cfg(not(target_os = "windows"))]
    { Err("A instalação automática está disponível apenas no Windows.".into()) }
}

fn open_minecraft_store() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").args(["/C", "start", "", "ms-windows-store://pdp/?ProductId=9PGW18NPBZV5"])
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
        Command::new("explorer.exe").arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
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
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    { false }
}



fn fetch_release_versions() -> Result<Vec<String>, String> {
    let response = reqwest::blocking::get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .map_err(|e| format!("Falha ao consultar os servidores oficiais: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("O servidor de versões respondeu: {}", response.status()));
    }
    let manifest: VersionManifest = response.json().map_err(|e| format!("Manifesto inválido: {e}"))?;
    Ok(manifest.versions.into_iter().filter(|v| v.kind == "release").map(|v| v.id).take(100).collect())
}

fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").args(["/C", "start", "", url]).spawn()
            .map(|_| ()).map_err(|e| format!("Não consegui abrir o navegador: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    { let _ = url; Err("A abertura automática de links está configurada apenas para Windows.".into()) }
}

fn open_official_download() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd").args(["/C", "start", "", "https://www.minecraft.net/download"]).spawn()
            .map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    { Err("Abre https://www.minecraft.net/download no navegador.".into()) }
}


#[derive(Deserialize)]
struct VersionManifest { versions: Vec<VersionEntry> }
#[derive(Deserialize)]
struct VersionEntry { id: String, #[serde(rename = "type")] kind: String }

struct GojoLauncher {
    settings: Settings,
    status: String,
    available_versions: Vec<String>,
    device_login: Option<crate::microsoft_auth::DeviceLogin>,
    authenticated: Option<crate::microsoft_auth::AuthenticatedMinecraft>,
}

impl Default for GojoLauncher {
    fn default() -> Self { Self { settings: load_settings(), status: "Escolhe uma edição para começar.".into(), available_versions: vec!["1.21.11".into(), "1.21.10".into(), "1.21.8".into(), "1.20.1".into()], device_login: None, authenticated: None } }
}

impl eframe::App for GojoLauncher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(65, 92, 170);
        style.visuals.selection.bg_fill = egui::Color32::from_rgb(65, 92, 170);
        ctx.set_style(style);

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                ui.heading(egui::RichText::new("GOJO LAUNCHER").size(32.0).strong().color(egui::Color32::from_rgb(145, 170, 255)));
                ui.label("O teu Minecraft, do teu jeito");
                ui.add_space(16.0);
            });
            ui.horizontal(|ui| {
                if ui.selectable_label(self.settings.edition == Edition::Java, "☕  JAVA EDITION").clicked() {
                    self.settings.edition = Edition::Java;
                    self.status.clear();
                }
                if ui.selectable_label(self.settings.edition == Edition::Bedrock, "🟩  BEDROCK EDITION").clicked() {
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
                    ui.heading("Conta Microsoft");
                    if let Some(session) = &self.authenticated {
                        ui.label(format!("Sessão ativa: {} (Minecraft Java)", session.profile.name));
                        if ui.button("Terminar sessão").clicked() {
                            self.authenticated = None;
                            self.device_login = None;
                            self.status = "Sessão terminada. O token foi removido da memória.".into();
                        }
                    } else {
                        if ui.button("Entrar com Microsoft").clicked() {
                            self.status = "A pedir código de autenticação...".into();
                            match crate::microsoft_auth::request_device_code() {
                                Ok(code) => {
                                    self.status = "Código criado. Abre o endereço indicado e autoriza a aplicação.".into();
                                    self.device_login = Some(code);
                                }
                                Err(e) => self.status = e,
                            }
                        }
                        if let Some(code) = &self.device_login {
                            ui.label("1. Abre este endereço e introduz o código:");
                            ui.hyperlink_to(&code.verification_uri, &code.verification_uri);
                            ui.heading(egui::RichText::new(&code.user_code).size(26.0).strong());
                            ui.label(&code.message);
                            if ui.button("Já autorizei — concluir login").clicked() {
                                let pending = self.device_login.clone();
                                self.status = "A aguardar confirmação Microsoft...".into();
                                if let Some(pending) = pending {
                                    match crate::microsoft_auth::complete_device_login(&pending) {
                                        Ok(session) => {
                                            self.settings.nickname = session.profile.name.clone();
                                            self.status = format!("Sessão iniciada: {}", session.profile.name);
                                            self.authenticated = Some(session);
                                            self.device_login = None;
                                        }
                                        Err(e) => self.status = format!("Login não concluído: {e}"),
                                    }
                                }
                            }
                            if ui.button("Cancelar código").clicked() {
                                self.device_login = None;
                                self.status = "Pedido de login cancelado.".into();
                            }
                        }
                    }
                    ui.separator();
                    ui.label("Versão preferida (lista oficial de lançamentos Mojang)");
                    if ui.button("Atualizar lista de versões").clicked() {
                        match fetch_release_versions() {
                            Ok(versions) => { self.available_versions = versions; self.status = "Lista oficial de versões atualizada.".into(); }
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
                    ui.add(egui::Slider::new(&mut self.settings.ram_gb, 1..=8).suffix(" GB"));
                } else {
                    ui.label("O Bedrock é iniciado pela aplicação oficial instalada no Windows.");
                }
            });
            ui.add_space(12.0);
            if self.settings.edition == Edition::Java {
                if ui.button("⬇  INSTALAR VERSÃO JAVA COMPLETA").clicked() {
                    let version = self.settings.java_version.clone();
                    self.status = format!("A instalar Minecraft Java {version}... aguarda.");
                    ctx.request_repaint();
                    self.status = match crate::installer::install_complete_java_version(&version) {
                        Ok(path) => format!("Minecraft Java {version} instalado. Client: {}", path.display()),
                        Err(e) => format!("Erro na instalação: {e}"),
                    };
                }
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
                ui.label("O Gojo precisa do Minecraft Launcher oficial e de um Java compatível.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Verificar Java instalado").clicked() {
                        self.status = match detect_java() { Ok(v) => format!("Java OK: {v}"), Err(e) => e };
                    }
                    if ui.button("Instalar Java 21 (Temurin)").clicked() {
                        self.status = match install_java_runtime() { Ok(v) => v, Err(e) => e };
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
                ui.label("As contas Microsoft são autenticadas no serviço oficial. O Gojo não guarda palavras-passe nem cria contas offline.");
            });
            ui.collapsing("Ferramentas e pastas do Minecraft Java", |ui| {
                ui.label(if check_java_launcher() { "Launcher Java encontrado no menu Iniciar." } else { "Launcher Java não encontrado no menu Iniciar." });
                if ui.button("Abrir pasta .minecraft").clicked() {
                    self.status = match minecraft_dir().ok_or("APPDATA não encontrado.".to_string()).and_then(|p| open_folder(&p).map(|_| "A abrir .minecraft.".to_string())) {
                        Ok(m) => m, Err(e) => e,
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
            ui.collapsing("Instaladores oficiais e mods", |ui| {
                ui.label("Estes botões abrem os sites oficiais; o Gojo ainda não instala loaders ou mods sozinho.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Fabric Installer").clicked() {
                        self.status = match open_url("https://fabricmc.net/use/installer/") { Ok(()) => "A abrir o instalador oficial do Fabric.".into(), Err(e) => e };
                    }
                    if ui.button("Forge Installer").clicked() {
                        self.status = match open_url("https://files.minecraftforge.net/") { Ok(()) => "A abrir o site oficial do Forge.".into(), Err(e) => e };
                    }
                    if ui.button("Modrinth").clicked() {
                        self.status = match open_url("https://modrinth.com/app") { Ok(()) => "A abrir o Modrinth.".into(), Err(e) => e };
                    }
                    if ui.button("CurseForge").clicked() {
                        self.status = match open_url("https://www.curseforge.com/download/app") { Ok(()) => "A abrir o CurseForge.".into(), Err(e) => e };
                    }
                    if ui.button("Minecraft Bedrock").clicked() {
                        self.status = match open_url("https://www.minecraft.net/download") { Ok(()) => "A abrir a página oficial do Minecraft para obter o Bedrock.".into(), Err(e) => e };
                    }
                });
            });
            ui.add_space(8.0);
            if ui.button(egui::RichText::new("▶  JOGAR").size(20.0).strong()).clicked() {
                let saved = save_settings(&self.settings);
                self.status = match saved {
                    Err(e) => format!("Não consegui guardar as definições: {e}"),
                    Ok(()) => match self.settings.edition {
                        Edition::Bedrock => match launch_edition(Edition::Bedrock) { Ok(m) => m, Err(e) => e },
                        Edition::Java => {
                            if let Some(session) = &self.authenticated {
                                let player = crate::java_launcher::PlayerAuth {
                                    username: session.profile.name.clone(),
                                    uuid: session.profile.id.clone(),
                                    access_token: session.access_token.clone(),
                                };
                                match crate::java_launcher::launch_java(&self.settings.java_version, &player, self.settings.ram_gb) {
                                    Ok(_) => format!("Minecraft Java {} iniciado.", self.settings.java_version),
                                    Err(e) => format!("Não foi possível iniciar o jogo: {e}"),
                                }
                            } else {
                                "Inicia sessão com uma conta Microsoft que tenha Minecraft Java para jogar.".into()
                            }
                        }
                    },
                };
            }
            ui.add_space(10.0);
            ui.label(egui::RichText::new(&self.status).color(egui::Color32::LIGHT_BLUE));
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.separator();
                ui.label("Gojo Launcher 0.6 • Instalação e diagnóstico Java");
                ui.label("Nota: perfil local não substitui autenticação Microsoft nem permite entrar em servidores premium.");
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 540.0]).with_min_inner_size([640.0, 440.0]),
        ..Default::default()
    };
    eframe::run_native("Launcher Gojo", options, Box::new(|_cc| Ok(Box::<GojoLauncher>::default())))
}
