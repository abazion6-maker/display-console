use crate::model::*;
use crate::theme::*;
use crate::widgets::*;
use egui::{RichText, Ui};

pub fn ui(ui: &mut Ui, state: &mut State) {
    page_title(
        ui,
        "Health Check",
        "Inspect server state, VPN conflicts, flagged drivers and binary readiness",
    );

    section_header(ui, "DIAGNOSTIC SUITE");
    card(ui, |ui| {
        ui.label(
            RichText::new(
                "Runs an ordered check across sharing state, display drivers, offline devices, incompatible apps, active VPN adapters, firewall and components.",
            )
            .size(12.5)
            .color(TEXT_SECONDARY),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if accent_button(ui, "Run Health Check").clicked() {
                state.run_troubleshoot();
            }
            if state.troubleshoot_results.is_some()
                && action_button(ui, "Clear Results").clicked()
            {
                state.troubleshoot_results = None;
            }
        });
    });

    ui.add_space(10.0);
    let results = state.troubleshoot_results.clone();
    match results {
        None => {
            soft_card(ui, |ui| {
                ui.label(
                    RichText::new("No health report generated yet. Click Run Health Check above.")
                        .size(12.5)
                        .color(TEXT_SECONDARY),
                );
            });
        }
        Some(list) => {
            let passed = list.iter().filter(|r| r.passed).count();
            let issues = list.len().saturating_sub(passed);
            section_header(
                ui,
                &format!("REPORT  ·  {} passed, {} attention", passed, issues),
            );
            for (i, r) in list.iter().enumerate() {
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{}.", i + 1))
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                        ui.label(
                            RichText::new(&r.title)
                                .size(13.5)
                                .strong()
                                .color(TEXT_TITLE),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if r.passed {
                                status_pill(ui, "PASS", ACCENT_BRIGHT);
                            } else {
                                status_pill(ui, "CHECK", WARN);
                            }
                        });
                    });
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(&r.detail)
                            .size(12.0)
                            .color(if r.passed { TEXT_SECONDARY } else { WARN }),
                    );
                });
                ui.add_space(6.0);
            }
        }
    }
}
