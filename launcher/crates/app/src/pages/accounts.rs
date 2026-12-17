//! Accounts page: Microsoft OAuth Authorization Code + PKCE sign-in, account
//! list, set active and logout.

use auth::{Account, REDIRECT_URI};
use egui::{Align, Layout, RichText, Ui};

use crate::pages::{error_line, muted, page_header};
use crate::state::{AppCommand, AppState, AuthFlowStatus, parse_code_from_url};
use crate::theme::Theme;
use crate::ui::{anim, is_narrow};

pub fn show(ui: &mut Ui, state: &mut AppState) {
    let theme = state.theme;
    let client_id_configured = state.client_id_configured();
    page_header(
        ui,
        &theme,
        "Accounts",
        Some("Sign in with a Microsoft account that owns Minecraft and choose the active account."),
    );

    // ----- Microsoft PKCE sign-in -------------------------------------------
    theme.card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            theme.section_heading(ui, "Microsoft sign-in");
            let can_cancel = state.auth_starting
                || state.auth_flow.as_ref().is_some_and(|flow| {
                    matches!(
                        flow.status,
                        AuthFlowStatus::OpeningBrowser
                            | AuthFlowStatus::WaitingForRedirect
                            | AuthFlowStatus::ExchangingCode
                            | AuthFlowStatus::CompletingXbox
                    )
                });
            if can_cancel && theme.button(ui, "Cancel", false, true).clicked() {
                state.cancel_auth();
            }
        });
        ui.add_space(6.0);

        if !client_id_configured {
            show_mce_steps(ui, &theme);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if theme
                    .button(ui, "Sign in with Microsoft", false, true)
                    .clicked()
                {
                    state.set_auth_error(
                        "Microsoft sign-in is not configured. Register an Azure app, complete MCE review, and set ROSTY_MS_CLIENT_ID (see docs/development/MCE-REVIEW.md).",
                    );
                }
                if state.auth_flow.is_some()
                    && theme.button(ui, "Dismiss", false, true).clicked()
                {
                    state.dismiss_auth();
                }
            });
        } else if state.auth_starting {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new("Opening Microsoft sign-in in your browser…")
                        .size(13.0)
                        .color(theme.text_secondary),
                );
            });
        } else if let Some(flow) = state.auth_flow.clone() {
            match &flow.status {
                AuthFlowStatus::OpeningBrowser => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(
                                flow.message
                                    .clone()
                                    .unwrap_or_else(|| "Opening browser…".to_string()),
                            )
                            .size(13.0)
                            .color(theme.text_secondary),
                        );
                    });
                }
                AuthFlowStatus::WaitingForRedirect => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(
                                flow.message
                                    .clone()
                                    .unwrap_or_else(|| "Waiting for the browser redirect…".to_string()),
                            )
                            .size(13.0)
                            .color(theme.text_secondary),
                        );
                    });
                    if let Some(url) = &flow.auth_url {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            muted(ui, &theme, url);
                            if theme.button(ui, "Copy URL", false, true).clicked() {
                                ui.ctx().copy_text(url.clone());
                            }
                        });
                    }
                    ui.add_space(8.0);
                    muted(
                        ui,
                        &theme,
                        "If the browser did not redirect automatically, paste the final redirected URL here:",
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.auth_redirect_url)
                            .hint_text("Paste the redirected URL here")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(6.0);
                    let has_url = !state.auth_redirect_url.trim().is_empty();
                    ui.horizontal(|ui| {
                        if theme.button(ui, "Continue", has_url, has_url).clicked() && has_url {
                            match (
                                parse_code_from_url(&state.auth_redirect_url),
                                flow.code_verifier.clone(),
                            ) {
                                (Some(code), Some(verifier)) => {
                                    state.send(AppCommand::CompleteAuthCode { code, verifier });
                                }
                                (None, _) => {
                                    state.set_auth_error(
                                        "No authorization code was found in the pasted URL.",
                                    );
                                }
                                (_, None) => {
                                    state.set_auth_error(
                                        "Sign-in state was lost. Cancel and start again.",
                                    );
                                }
                            }
                        }
                        if theme.button(ui, "Cancel", false, true).clicked() {
                            state.cancel_auth();
                        }
                    });
                }
                AuthFlowStatus::ExchangingCode => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(
                                flow.message
                                    .clone()
                                    .unwrap_or_else(|| "Exchanging authorization code for tokens…".to_string()),
                            )
                            .size(13.0)
                            .color(theme.text_secondary),
                        );
                    });
                }
                AuthFlowStatus::CompletingXbox => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(
                                flow.message
                                    .clone()
                                    .unwrap_or_else(|| "Completing Xbox Live and Minecraft sign-in…".to_string()),
                            )
                            .size(13.0)
                            .color(theme.text_secondary),
                        );
                    });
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
                AuthFlowStatus::Failed(message) => {
                    error_line(ui, &theme, message);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if theme.button(ui, "Retry", true, true).clicked() {
                            state.dismiss_auth();
                            state.auth_redirect_url.clear();
                            state.send(AppCommand::BeginAuthCode);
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
                        if theme.button(ui, "Retry", true, true).clicked() {
                            state.dismiss_auth();
                            state.auth_redirect_url.clear();
                            state.send(AppCommand::BeginAuthCode);
                        }
                        if theme.button(ui, "Dismiss", false, true).clicked() {
                            state.dismiss_auth();
                        }
                    });
                }
            }
        } else {
            muted(
                ui,
                &theme,
                "Sign in with your Microsoft account using OAuth Authorization Code + PKCE. Your browser opens for sign-in and the launcher receives the redirect on localhost.",
            );
            ui.add_space(6.0);
            if theme.button(ui, "Sign in with Microsoft", true, true).clicked() {
                state.auth_redirect_url.clear();
                state.send(AppCommand::BeginAuthCode);
            }
        }

        let show_error = state.auth_flow.as_ref().is_none_or(|flow| {
            !matches!(flow.status, AuthFlowStatus::Failed(_))
        });
        if let Some(error) = &state.auth_error
            && show_error
        {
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

fn show_mce_steps(ui: &mut Ui, theme: &Theme) {
    egui::Frame::new()
        .fill(theme.soft(theme.warning, 0.10))
        .stroke(egui::Stroke::new(1.0, theme.soft(theme.warning, 0.45)))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.label(
                RichText::new("Microsoft sign-in is not configured")
                    .size(15.0)
                    .strong()
                    .color(theme.text),
            );
            ui.add_space(4.0);
            muted(
                ui,
                theme,
                "No public or third-party client id is bundled. Register your own Azure application and complete Minecraft API access review:",
            );
            ui.add_space(4.0);
            let steps = [
                format!(
                    "1. In the Azure portal, register an app named \"Rosty Client\" (Personal Microsoft accounts only) with Web redirect URI {REDIRECT_URI}."
                ),
                "2. Add the delegated API permission XboxLive.signin; offline_access is requested in the scope.".to_string(),
                "3. Submit the application (client) id at https://aka.ms/mce-reviewappid for Minecraft API review and wait for approval.".to_string(),
                "4. Set ROSTY_MS_CLIENT_ID to your Application (client) id and restart Rosty.".to_string(),
            ];
            for step in &steps {
                ui.add(
                    egui::Label::new(RichText::new(step).size(13.0).color(theme.text_secondary))
                        .wrap(),
                );
            }
            ui.add_space(4.0);
            muted(
                ui,
                theme,
                "See docs/development/MCE-REVIEW.md for the full procedure.",
            );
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
                        if account.needs_relogin {
                            theme.badge(ui, "Sign-in required", theme.warning);
                        } else if account.is_expired() {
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
