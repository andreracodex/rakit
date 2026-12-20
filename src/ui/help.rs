use eframe::egui::{self, Frame, Margin, RichText, Rounding, Stroke};

use super::{t, RakitApp, BG_PANEL, BORDER, TEXT_MUTED, TEXT_PRI};

impl RakitApp {
    pub(super) fn ui_help(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(t(self.lang, "Bantuan & Tentang", "Help & About"))
                .strong()
                .size(17.0)
                .color(TEXT_PRI),
        );
        ui.label(
            RichText::new(t(
                self.lang,
                "Kredit penggunaan aplikasi, lisensi, dan kontak developer",
                "Application credits, license, and developer contact",
            ))
            .monospace()
            .size(12.0)
            .color(TEXT_MUTED),
        );
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(12.0);

        egui::ScrollArea::vertical()
            .id_salt("help_main_scroll")
            .show(ui, |ui| {
                // Card 1: Developer & Contact
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(t(
                                self.lang,
                                "Pengembang & Kontak",
                                "Developer & Contact",
                            ))
                            .strong()
                            .size(14.0)
                            .color(TEXT_PRI),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Author  :").monospace().size(12.0).color(TEXT_MUTED));
                            ui.label(RichText::new("Tirta Rachmandiri").monospace().size(12.0).color(TEXT_PRI));
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Email   :").monospace().size(12.0).color(TEXT_MUTED));
                            ui.hyperlink_to(
                                RichText::new("do.not.reply.this.email.oke@gmail.com").monospace().size(12.0),
                                "mailto:do.not.reply.this.email.oke@gmail.com",
                            );
                            if ui.small_button(t(self.lang, "Salin", "Copy")).clicked() {
                                ui.ctx().copy_text("do.not.reply.this.email.oke@gmail.com".to_string());
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("GitHub  :").monospace().size(12.0).color(TEXT_MUTED));
                            ui.hyperlink_to(
                                RichText::new("https://github.com/andreracodex/rakit")
                                    .monospace()
                                    .size(12.0),
                                "https://github.com/andreracodex/rakit",
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Docs    :").monospace().size(12.0).color(TEXT_MUTED));
                            ui.hyperlink_to(
                                RichText::new(t(
                                    self.lang,
                                    "Panduan Penggunaan Lengkap (docs/USAGE.md)",
                                    "Complete Usage Guide (docs/USAGE.md)",
                                ))
                                .size(12.0),
                                "https://github.com/andreracodex/rakit/blob/main/docs/USAGE.md",
                            );
                        });
                    });

                ui.add_space(12.0);

                // Card 2: Credits
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(t(
                                self.lang,
                                "Kredit & Pustaka / Tool Pihak Ketiga",
                                "Credits & Third-Party Libraries / Tools",
                            ))
                            .strong()
                            .size(14.0)
                            .color(TEXT_PRI),
                        );
                        ui.add_space(6.0);
                        let credits = [
                            ("eframe / egui", "MIT / Apache-2.0 — Cross-platform immediate mode GUI in Rust"),
                            ("clap", "MIT / Apache-2.0 — Command-line argument parser"),
                            ("rfd", "MIT — Native file & folder dialogs"),
                            ("thiserror", "MIT / Apache-2.0 — Structured error handling"),
                            ("Android Platform-Tools (adb, aapt2)", "Apache-2.0 / Android SDK License — Google"),
                            ("scrcpy", "Apache-2.0 — Screen mirroring (Genymobile)"),
                            ("jadx", "Apache-2.0 — Dex to Java decompiler (skylot)"),
                            ("Apktool", "Apache-2.0 — APK reverse engineering tool (iBotPeaches)"),
                        ];
                        for (name, desc) in credits {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("• {}", name)).monospace().size(12.0).color(TEXT_PRI));
                                ui.label(RichText::new(format!("— {}", desc)).size(12.0).color(TEXT_MUTED));
                            });
                        }
                    });

                ui.add_space(12.0);

                // Card 3: License
                Frame::none()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(t(self.lang, "Lisensi (MIT License)", "License (MIT License)"))
                                .strong()
                                .size(14.0)
                                .color(TEXT_PRI),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Copyright (c) 2026 Tirta Rachmandiri (do.not.reply.this.email.oke@gmail.com)\n\n\
                                Permission is hereby granted, free of charge, to any person obtaining a copy \
                                of this software and associated documentation files (the \"Software\"), to deal \
                                in the Software without restriction, including without limitation the rights \
                                to use, copy, modify, merge, publish, distribute, sublicense, and/or sell \
                                copies of the Software, and to permit persons to whom the Software is \
                                furnished to do so, subject to the following conditions:\n\n\
                                The above copyright notice and this permission notice shall be included in all \
                                copies or substantial portions of the Software.",
                            )
                            .size(11.5)
                            .color(TEXT_MUTED),
                        );
                    });
            });
    }
}
