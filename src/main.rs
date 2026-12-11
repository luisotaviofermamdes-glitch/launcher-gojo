use eframe::egui;

#[derive(Default)]
struct GojoLauncher {
    username: String,
    version: String,
    status: String,
}

impl eframe::App for GojoLauncher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.heading(egui::RichText::new("GOJO LAUNCHER").size(34.0).strong());
                ui.label("Minecraft Java • Launcher independente");
                ui.add_space(20.0);
            });

            ui.group(|ui| {
                ui.heading("Perfil");
                ui.label("Nome do jogador (perfil local)");
                ui.text_edit_singleline(&mut self.username);
                ui.add_space(8.0);
                ui.label("Versão");
                egui::ComboBox::from_id_salt("minecraft_version")
                    .selected_text(if self.version.is_empty() { "Selecionar versão" } else { &self.version })
                    .show_ui(ui, |ui| {
                        for v in ["1.21.11", "1.21.10", "1.20.1"] {
                            ui.selectable_value(&mut self.version, v.to_string(), v);
                        }
                    });
            });

            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.button("Verificar configuração").clicked() {
                    self.status = "Interface inicial pronta. A autenticação e o motor de instalação ainda serão ligados.".into();
                }
                if ui.button("Jogar").clicked() {
                    self.status = "Ainda falta implementar a instalação e inicialização do Minecraft.".into();
                }
            });
            ui.add_space(12.0);
            ui.label(egui::RichText::new(&self.status).color(egui::Color32::LIGHT_BLUE));
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.separator();
                ui.label("Launcher Gojo • Projeto em desenvolvimento");
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760.0, 520.0])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Launcher Gojo",
        options,
        Box::new(|_cc| Ok(Box::<GojoLauncher>::default())),
    )
}
