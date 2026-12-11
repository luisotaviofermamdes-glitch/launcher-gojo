use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Edition {
    #[default]
    Java,
    Bedrock,
}

impl Edition {
    fn label(self) -> &'static str {
        match self {
            Self::Java => "Minecraft Java",
            Self::Bedrock => "Minecraft Bedrock",
        }
    }
}

#[derive(Default)]
struct GojoLauncher {
    edition: Edition,
    username: String,
    java_version: String,
    status: String,
}

impl eframe::App for GojoLauncher {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.heading(egui::RichText::new("GOJO LAUNCHER").size(34.0).strong());
                ui.label("Escolhe a edição do Minecraft");
                ui.add_space(18.0);
            });

            ui.horizontal(|ui| {
                let java = ui.selectable_label(
                    self.edition == Edition::Java,
                    egui::RichText::new("JAVA EDITION").size(18.0).strong(),
                );
                if java.clicked() {
                    self.edition = Edition::Java;
                    self.status.clear();
                }

                let bedrock = ui.selectable_label(
                    self.edition == Edition::Bedrock,
                    egui::RichText::new("BEDROCK EDITION").size(18.0).strong(),
                );
                if bedrock.clicked() {
                    self.edition = Edition::Bedrock;
                    self.status.clear();
                }
            });

            ui.add_space(18.0);
            ui.group(|ui| {
                ui.heading(self.edition.label());
                ui.label("Nome do jogador");
                ui.text_edit_singleline(&mut self.username);

                match self.edition {
                    Edition::Java => {
                        ui.add_space(8.0);
                        ui.label("Versão Java");
                        egui::ComboBox::from_id_salt("java_version")
                            .selected_text(if self.java_version.is_empty() {
                                "Selecionar versão"
                            } else {
                                &self.java_version
                            })
                            .show_ui(ui, |ui| {
                                for version in ["1.21.11", "1.21.10", "1.20.1"] {
                                    ui.selectable_value(
                                        &mut self.java_version,
                                        version.to_string(),
                                        version,
                                    );
                                }
                            });
                    }
                    Edition::Bedrock => {
                        ui.add_space(8.0);
                        ui.label("Minecraft Bedrock para Windows");
                        ui.label("A instalação e a abertura da Bedrock ainda precisam de integração.");
                    }
                }
            });

            ui.add_space(16.0);
            if ui.button("Jogar").clicked() {
                self.status = match self.edition {
                    Edition::Java => "Java selecionado. Ainda falta ligar a instalação, autenticação e inicialização do jogo.".into(),
                    Edition::Bedrock => "Bedrock selecionado. Ainda falta integrar a deteção/abertura do Minecraft for Windows.".into(),
                };
            }

            ui.add_space(12.0);
            ui.label(egui::RichText::new(&self.status).color(egui::Color32::LIGHT_BLUE));

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.separator();
                ui.label("Launcher Gojo • Java e Bedrock • Em desenvolvimento");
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
