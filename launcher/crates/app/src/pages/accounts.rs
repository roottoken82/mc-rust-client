//! Accounts page: Microsoft device-code sign-in, account list, set active and
//! logout.

use auth::Account;
use egui::{Align, Layout, RichText, Ui};

use crate::pages::{error_line, muted, page_header};
use crate::state::{AppCommand, AppState, AuthFlowStatus};
use crate::theme::Theme;
use crate::ui::{anim, is_narrow};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    let device_code_available = state.device_code_available();
    page_header(
        ui,
        &theme,
        "Accounts",
        Some("Sign in with a Microsoft account that owns Minecraft and choose the active account."),
    );

    // ----- device-code sign in ----------------------------------------------
    theme.card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            theme.section_heading(ui, "Microsoft sign-in");
            let can_cancel = state.auth_starting
                || state
                    .auth_flow
                    .as_ref()
                    .is_some_and(|flow| flow.status == AuthFlowStatus::Pending);
            if can_cancel && theme.button(ui, "Cancel", false, true).clicked() {
                state.cancel_auth();
            }
        });
        ui.add_space(6.0);

        if state.auth_starting {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(if device_code_available {
                        "Requesting a device code from Microsoft…"
                    } else {
                        "Preparing Microsoft sign-in…"
                    })
                    .size(13.0)
                    .color(theme.text_secondary),
                );
            });
        } else if let Some(flow) = state.auth_flow.clone() {
            match &flow.status {
                AuthFlowStatus::AwaitingCode => {
                    ui.label(
                        RichText::new(
                            "Complete sign-in in your browser, then paste the final redirected URL here.",
                        )
                        .size(13.0)
                        .color(theme.text_secondary),
                    );
                    if let Some(url) = &flow.auth_url {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            muted(ui, &theme, url);
                            if theme.button(ui, "Copy URL", false, true).clicked() {
                                ui.ctx().copy_text(url.clone());
                            }
                        });
                    }
                    if let Some(message) = &flow.message {
                        muted(ui, &theme, message);
                    }
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.auth_redirect_url)
                            .hint_text("Paste the redirected URL here")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(6.0);
                    let has_url = !state.auth_redirect_url.trim().is_empty();
                    ui.horizontal(|ui| {
                        if theme.button(ui, "Continue", has_url, has_url).clicked() && has_url {
                            state.send(AppCommand::CompleteAuthCode {
                                url: state.auth_redirect_url.clone(),
                            });
                        }
                        if theme.button(ui, "Cancel", false, true).clicked() {
                            state.dismiss_auth();
                        }
                    });
                }
                AuthFlowStatus::Pending => {
                    if let Some(device) = &flow.device {
                        ui.label(
                            RichText::new("Enter this code at the verification page:")
                                .size(13.0)
                                .color(theme.text_secondary),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&device.user_code)
                                    .size(30.0)
                                    .strong()
                                    .monospace()
                                    .color(theme.accent_end),
                            );
                            if theme.button(ui, "Copy code", false, true).clicked() {
                                ui.ctx().copy_text(device.user_code.clone());
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new("Verification URL").color(theme.text_secondary),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&device.verification_uri)
                                        .strong()
                                        .color(theme.text),
                                )
                                .wrap(),
                            );
                            if theme.button(ui, "Copy URL", false, true).clicked() {
                                ui.ctx().copy_text(device.verification_uri.clone());
                            }
                        });
                        if let Some(message) = &device.message
                            && !message.trim().is_empty()
                        {
                            muted(ui, &theme, message);
                        }
                        if let Some(message) = &flow.message {
                            muted(ui, &theme, message);
                        }
                        let remaining = device
                            .expires_in
                            .saturating_sub(flow.started.elapsed().as_secs());
                        ui.horizontal(|ui| {
                            ui.spinner();
                            muted(
                                ui,
                                &theme,
                                &format!(
                                    "Polling every {}s · code expires in {}s",
                                    device.interval.max(1),
                                    remaining
                                ),
                            );
                        });
                    }
                }
                AuthFlowStatus::Succeeded => {
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                flow.message
                                    .clone()
                                    .unwrap_or_else(|| "Signed in.".to_string()),
                            )
                            .size(15.0)
                            .strong()
                            .color(theme.accent_end),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);
                    if theme.button(ui, "Done", true, true).clicked() {
                        state.dismiss_auth();
                    }
                }
                AuthFlowStatus::Expired => {
                    error_line(
                        ui,
                        &theme,
                        flow.message
                            .as_deref()
                            .unwrap_or("Device code expired — start again."),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if theme.button(ui, "Start again", true, true).clicked() {
                            state.dismiss_auth();
                            state.send(if device_code_available {
                                AppCommand::BeginDeviceCode
                            } else {
                                AppCommand::BeginAuthCode
                            });
                        }
                        if theme.button(ui, "Dismiss", false, true).clicked() {
                            state.dismiss_auth();
                        }
                    });
                }
                AuthFlowStatus::Declined => {
                    error_line(
                        ui,
                        &theme,
                        flow.message
                            .as_deref()
                            .unwrap_or("Authorization was declined."),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if theme.button(ui, "Start again", true, true).clicked() {
                            state.dismiss_auth();
                            state.send(if device_code_available {
                                AppCommand::BeginDeviceCode
                            } else {
                                AppCommand::BeginAuthCode
                            });
                        }
                        if theme.button(ui, "Dismiss", false, true).clicked() {
                            state.dismiss_auth();
                        }
                    });
                }
                AuthFlowStatus::Canceled => {
                    muted(
                        ui,
                        &theme,
                        flow.message.as_deref().unwrap_or("Sign-in canceled."),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if theme.button(ui, "Start again", true, true).clicked() {
                            state.dismiss_auth();
                            state.send(if device_code_available {
                                AppCommand::BeginDeviceCode
                            } else {
                                AppCommand::BeginAuthCode
                            });
                        }
                        if theme.button(ui, "Dismiss", false, true).clicked() {
                            state.dismiss_auth();
                        }
                    });
                }
                AuthFlowStatus::Failed(message) => {
                    error_line(ui, &theme, message);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if theme.button(ui, "Start again", true, true).clicked() {
                            state.dismiss_auth();
                            state.send(if device_code_available {
                                AppCommand::BeginDeviceCode
                            } else {
                                AppCommand::BeginAuthCode
                            });
                        }
                        if theme.button(ui, "Dismiss", false, true).clicked() {
                            state.dismiss_auth();
                        }
                    });
                }
            }
        } else if device_code_available {
            muted(
                ui,
                &theme,
                "Starting sign-in requests a Microsoft device code. Set ROSTY_MS_CLIENT_ID to the Azure application id registered by the operator.",
            );
            ui.add_space(6.0);
            if theme.button(ui, "Sign in with Microsoft", true, true).clicked() {
                state.send(AppCommand::BeginDeviceCode);
            }
        } else {
            muted(
                ui,
                &theme,
                "Sign in with your Microsoft account in the browser, then paste the redirected URL back here.",
            );
            ui.add_space(6.0);
            if theme.button(ui, "Sign in with Microsoft", true, true).clicked() {
                state.auth_redirect_url.clear();
                state.send(AppCommand::BeginAuthCode);
            }
        }

        if let Some(error) = &state.auth_error {
            ui.add_space(6.0);
            error_line(ui, &theme, error);
        }
    });

    ui.add_space(12.0);

    // ----- account list ------------------------------------------------------
    theme.card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            theme.section_heading(ui, "Saved accounts");
            if state.accounts_loading {
                ui.spinner();
            }
            if theme.button(ui, "Refresh", false, true).clicked() {
                state.request_accounts_refresh();
            }
        });
        if let Some(error) = &state.accounts_error {
            ui.add_space(4.0);
            error_line(ui, &theme, error);
        }
        ui.add_space(6.0);
        if state.accounts.is_empty() {
            muted(ui, &theme, "No signed-in accounts yet.");
        } else {
            let accounts = state.accounts.clone();
            let active = state.active_uuid.clone();
            for account in &accounts {
                account_row(ui, &theme, account, active.as_deref(), state);
                ui.add_space(6.0);
            }
        }
    });
}

fn account_row(
    ui: &mut Ui,
    theme: &Theme,
    account: &Account,
    active: Option<&str>,
    state: &mut AppState,
) {
    let is_active = active == Some(account.uuid.as_str());
    anim::hover_scale_scope(ui, |ui| {
        egui::Frame::new()
            .fill(theme.card_bg)
            .stroke(egui::Stroke::new(
                1.0,
                if is_active {
                    theme.accent_start
                } else {
                    theme.border()
                },
            ))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                if is_active {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 3.0),
                        egui::Sense::hover(),
                    );
                    theme.gradient_rect(ui.painter(), rect, 1.5);
                    ui.add_space(4.0);
                }
                let actions = |ui: &mut Ui, state: &mut AppState| {
                    ui.horizontal_wrapped(|ui| {
                        if theme.button(ui, "Log out", false, true).clicked() {
                            let uuid = account.uuid.clone();
                            state.send(AppCommand::RemoveAccount { uuid });
                        }
                        if theme
                            .button(
                                ui,
                                if is_active { "Active" } else { "Set active" },
                                is_active,
                                !is_active,
                            )
                            .clicked()
                        {
                            state.send(AppCommand::SetActiveAccount {
                                uuid: account.uuid.clone(),
                            });
                        }
                    });
                };
                let info = |ui: &mut Ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&account.username)
                                    .size(15.0)
                                    .strong()
                                    .color(theme.text),
                            )
                            .wrap(),
                        );
                        if is_active {
                            theme.badge(ui, "Active", theme.success);
                        }
                        if account.is_expired() {
                            theme.badge(ui, "Token expired", theme.warning);
                        }
                    });
                    muted(
                        ui,
                        theme,
                        &format!(
                            "UUID {} · expires {}",
                            account.uuid,
                            account.expires_at.format("%Y-%m-%d %H:%M UTC")
                        ),
                    );
                };
                if is_narrow(ui, 520.0) {
                    info(ui);
                    ui.add_space(4.0);
                    actions(ui, state);
                } else {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| info(ui));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            actions(ui, state);
                        });
                    });
                }
            });
    });
}
