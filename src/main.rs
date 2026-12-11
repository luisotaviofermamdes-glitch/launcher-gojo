#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

pub mod microsoft_auth;
pub mod version_manager;
pub mod library_assets;
pub mod java_launcher;
pub mod installer;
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



fn fetch_release_versions() -> Result<Vec<String>, String> {
    let response = reqwest::blocking::get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .map_err(|e| format!("Falha ao consultar os servidores oficiais: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("O servidor de versões respondeu: {}", response.status()));
    }
    let manifest: VersionManifest = response.json().map_err(|e| format!("Manifesto inválido: {e}"))?;
    // O manifesto v2 inclui releases, snapshots, betas e alphas históricas.
    Ok(manifest.versions.into_iter().map(|v| v.id).collect())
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


#[derive(Deserialize)]
struct VersionManifest { versions: Vec<VersionEntry> }
#[derive(Deserialize)]
struct VersionEntry { id: String }

struct GojoLauncher {
    settings: Settings,
    status: String,
    available_versions: Vec<String>,
    launch_receiver: Option<Receiver<Result<String, String>>>,
    launching: bool,
    selected_java_major: u64,
    java_install_receiver: Option<Receiver<Result<String, String>>>,
    java_installing: bool,
}

impl Default for GojoLauncher {
    fn default() -> Self { Self { settings: load_settings(), status: "Escolhe uma edição para começar.".into(), available_versions: vec!["1.21.11".into()], launch_receiver: None, launching: false, selected_java_major: 21, java_install_receiver: None, java_installing: false } }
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
                    ui.label("Versão do Minecraft (releases, snapshots e versões históricas)");
                    if ui.button("Carregar todas as versões oficiais").clicked() {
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
