use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, TextEdit, Ui, Vec2};

use crate::api::{MoodleClient, SitePublicConfig};
use crate::core::{AppIdentity, RecentSite, SavedAccount};

use super::icons::{paint_icon, Icon};
use super::theme::{
    avatar_circle, card_frame, icon_only_button, initials_from_name, moodle_logo_badge, pill_badge,
    primary_button, primary_icon_button, secondary_button, secondary_icon_button,
    truncate_ellipsis, MoodlePalette, MOODLE_BLUE, MOODLE_GREEN, MOODLE_ORANGE, MOODLE_RED,
};

#[derive(Debug, Default)]
pub struct SiteSelectorState {
    pub site_url_input: String,
    pub verified_site: Option<SitePublicConfig>,
    pub username: String,
    pub password: String,
    pub manual_token: String,
    pub show_token_mode: bool,
    pub show_password: bool,
    pub busy: bool,
    pub error_message: Option<String>,
}

pub enum SiteSelectorAction {
    VerifySite(String),
    RemoveRecentSite(String),
    LoginWithPassword {
        site_url: String,
        site_name: String,
        username: String,
        password: String,
    },
    LoginWithToken {
        site_url: String,
        site_name: String,
        token: String,
    },
    SwitchSavedAccount(String),
    DeleteSavedAccount(String),
    CancelToActiveAccount,
}

pub fn render_site_selector(
    ui: &mut Ui,
    pal: &MoodlePalette,
    logo: Option<&egui::TextureHandle>,
    state: &mut SiteSelectorState,
    recent_sites: &[RecentSite],
    saved_accounts: &[SavedAccount],
    can_cancel: bool,
) -> Option<SiteSelectorAction> {
    let mut action = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(30.0);

            let identity = AppIdentity::current();
            moodle_logo_badge(ui, logo, 58.0);
            ui.add_space(10.0);
            ui.label(
                RichText::new(identity.window_title())
                    .size(22.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.label(
                RichText::new("Connect to your Moodle learning environment")
                    .size(13.0)
                    .color(pal.text_muted),
            );

            if can_cancel {
                ui.add_space(8.0);
                if secondary_icon_button(ui, pal, Icon::ArrowLeft, "Back to workspace").clicked() {
                    action = Some(SiteSelectorAction::CancelToActiveAccount);
                }
            }

            ui.add_space(18.0);

            let width = ui.available_width().min(460.0);
            ui.allocate_ui_with_layout(
                Vec2::new(width, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    // Saved Accounts section
                    if !saved_accounts.is_empty() && state.verified_site.is_none() {
                        card_frame(pal).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new("Saved Accounts")
                                    .size(13.0)
                                    .strong()
                                    .color(pal.text_secondary),
                            );
                            ui.add_space(6.0);

                            for acc in saved_accounts {
                                Frame::NONE
                                    .fill(pal.bg_subtle)
                                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            avatar_circle(
                                                ui,
                                                &initials_from_name(&acc.fullname),
                                                MOODLE_ORANGE,
                                                32.0,
                                            );
                                            ui.add_space(4.0);
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                ui.label(
                                                    RichText::new(truncate_ellipsis(
                                                        &acc.site_name,
                                                        28,
                                                    ))
                                                    .size(13.0)
                                                    .strong()
                                                    .color(pal.text_primary),
                                                );
                                                ui.label(
                                                    RichText::new(truncate_ellipsis(
                                                        &format!(
                                                            "{} · {}",
                                                            acc.fullname,
                                                            acc.site_url
                                                                .trim_start_matches("https://")
                                                                .trim_start_matches("http://")
                                                        ),
                                                        36,
                                                    ))
                                                    .size(11.5)
                                                    .color(pal.text_muted),
                                                );
                                            });
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if icon_only_button(
                                                        ui,
                                                        pal,
                                                        Icon::Trash,
                                                        "Remove account",
                                                    )
                                                    .clicked()
                                                    {
                                                        action = Some(
                                                            SiteSelectorAction::DeleteSavedAccount(
                                                                acc.id.clone(),
                                                            ),
                                                        );
                                                    }
                                                    if ui.add(primary_button("Open")).clicked() {
                                                        action = Some(
                                                            SiteSelectorAction::SwitchSavedAccount(
                                                                acc.id.clone(),
                                                            ),
                                                        );
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(5.0);
                            }
                        });
                        ui.add_space(12.0);
                    }

                    // Step 1: Enter Site URL
                    if state.verified_site.is_none() {
                        card_frame(pal).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new("Your Moodle Site")
                                    .size(15.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.label(
                                RichText::new(
                                    "Enter the web address of your school or organization's Moodle.",
                                )
                                .size(12.0)
                                .color(pal.text_muted),
                            );
                            ui.add_space(10.0);

                            // Clean aligned URL input with leading Globe icon
                            Frame::NONE
                                .fill(pal.bg_input)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        paint_icon(ui, Icon::Globe, 16.0, pal.text_muted);
                                        ui.add_space(4.0);
                                        let resp = ui.add_sized(
                                            [ui.available_width(), 22.0],
                                            TextEdit::singleline(&mut state.site_url_input)
                                                .frame(false)
                                                .hint_text("e.g. moodle.yourschool.edu"),
                                        );
                                        let enter_pressed = resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        if enter_pressed
                                            && !state.busy
                                            && !state.site_url_input.trim().is_empty()
                                        {
                                            action = Some(SiteSelectorAction::VerifySite(
                                                state.site_url_input.clone(),
                                            ));
                                        }
                                    });
                                });

                            ui.add_space(10.0);

                            ui.horizontal(|ui| {
                                let enabled =
                                    !state.busy && !state.site_url_input.trim().is_empty();
                                ui.add_enabled_ui(enabled, |ui| {
                                    if primary_icon_button(
                                        ui,
                                        Icon::ChevronRight,
                                        if state.busy {
                                            "Connecting..."
                                        } else {
                                            "Connect"
                                        },
                                    )
                                    .clicked()
                                    {
                                        action = Some(SiteSelectorAction::VerifySite(
                                            state.site_url_input.clone(),
                                        ));
                                    }
                                });
                                if state.busy {
                                    ui.add_space(4.0);
                                    ui.spinner();
                                }
                            });

                            if let Some(err) = &state.error_message {
                                ui.add_space(8.0);
                                error_box(ui, err);
                            }

                            // Last Used Sites — only shown when the user has actually connected before
                            if !recent_sites.is_empty() {
                                ui.add_space(14.0);
                                ui.separator();
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("Last Used")
                                        .size(12.0)
                                        .strong()
                                        .color(pal.text_muted),
                                );
                                ui.add_space(6.0);

                                for site in recent_sites {
                                    let host = site
                                        .site_url
                                        .trim_start_matches("https://")
                                        .trim_start_matches("http://");
                                    Frame::NONE
                                        .fill(pal.bg_subtle)
                                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            ui.set_min_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                paint_icon(ui, Icon::Globe, 15.0, MOODLE_ORANGE);
                                                ui.add_space(4.0);
                                                let info_resp = ui
                                                    .vertical(|ui| {
                                                        ui.spacing_mut().item_spacing.y = 1.0;
                                                        let title = if site.site_name.is_empty() {
                                                            host
                                                        } else {
                                                            &site.site_name
                                                        };
                                                        ui.label(
                                                            RichText::new(truncate_ellipsis(
                                                                title, 34,
                                                            ))
                                                            .size(13.0)
                                                            .strong()
                                                            .color(pal.text_primary),
                                                        );
                                                        ui.label(
                                                            RichText::new(host)
                                                                .size(11.0)
                                                                .color(pal.text_muted),
                                                        );
                                                    })
                                                    .response
                                                    .interact(egui::Sense::click());

                                                if info_resp.clicked() && !state.busy {
                                                    state.site_url_input = site.site_url.clone();
                                                    action = Some(SiteSelectorAction::VerifySite(
                                                        site.site_url.clone(),
                                                    ));
                                                }

                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        if icon_only_button(
                                                            ui,
                                                            pal,
                                                            Icon::Close,
                                                            "Remove from history",
                                                        )
                                                        .clicked()
                                                        {
                                                            action = Some(
                                                                SiteSelectorAction::RemoveRecentSite(
                                                                    site.site_url.clone(),
                                                                ),
                                                            );
                                                        }
                                                        if ui
                                                            .add_enabled(
                                                                !state.busy,
                                                                secondary_button("Use", pal),
                                                            )
                                                            .clicked()
                                                        {
                                                            state.site_url_input =
                                                                site.site_url.clone();
                                                            action =
                                                                Some(SiteSelectorAction::VerifySite(
                                                                    site.site_url.clone(),
                                                                ));
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                    ui.add_space(5.0);
                                }
                            }
                        });
                    } else if let Some(cfg) = state.verified_site.clone() {
                        // Step 2: Verified Site Login
                        card_frame(pal).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        RichText::new(if cfg.sitename.is_empty() {
                                            cfg.canonical_url()
                                        } else {
                                            &cfg.sitename
                                        })
                                        .size(17.0)
                                        .strong()
                                        .color(pal.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(cfg.canonical_url())
                                            .size(12.0)
                                            .color(pal.text_muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if secondary_icon_button(ui, pal, Icon::Switch, "Change")
                                        .clicked()
                                    {
                                        state.verified_site = None;
                                        state.error_message = None;
                                        state.password.clear();
                                        state.manual_token.clear();
                                    }
                                });
                            });

                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                pill_badge(
                                    ui,
                                    "Mobile API Ready",
                                    Color32::from_rgba_unmultiplied(46, 133, 64, 30),
                                    MOODLE_GREEN,
                                );
                                pill_badge(
                                    ui,
                                    cfg.login_mode_label(),
                                    Color32::from_rgba_unmultiplied(15, 108, 191, 26),
                                    MOODLE_BLUE,
                                );
                            });

                            ui.add_space(12.0);
                            ui.separator();
                            ui.add_space(10.0);

                            let sso_primary = cfg.typeoflogin == 2 || cfg.typeoflogin == 3;
                            let use_token_flow = sso_primary || state.show_token_mode;

                            if !use_token_flow {
                                ui.label(
                                    RichText::new("Username")
                                        .size(12.0)
                                        .strong()
                                        .color(pal.text_secondary),
                                );
                                ui.add_space(2.0);
                                ui.add_sized(
                                    [ui.available_width(), 34.0],
                                    TextEdit::singleline(&mut state.username)
                                        .hint_text("Username")
                                        .margin(Margin::symmetric(10, 7)),
                                );

                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("Password")
                                        .size(12.0)
                                        .strong()
                                        .color(pal.text_secondary),
                                );
                                ui.add_space(2.0);

                                let mut submit_enter = false;
                                ui.horizontal(|ui| {
                                    let field_w = (ui.available_width() - 36.0).max(160.0);
                                    let pw_resp = ui.add_sized(
                                        [field_w, 34.0],
                                        TextEdit::singleline(&mut state.password)
                                            .password(!state.show_password)
                                            .hint_text("Password")
                                            .margin(Margin::symmetric(10, 7)),
                                    );
                                    submit_enter = pw_resp.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));

                                    let eye = if state.show_password {
                                        Icon::EyeOff
                                    } else {
                                        Icon::Eye
                                    };
                                    if icon_only_button(ui, pal, eye, "Toggle password visibility")
                                        .clicked()
                                    {
                                        state.show_password = !state.show_password;
                                    }
                                });

                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    let can_submit = !state.busy
                                        && !state.username.trim().is_empty()
                                        && !state.password.is_empty();
                                    let mut do_login = submit_enter && can_submit;
                                    ui.add_enabled_ui(can_submit, |ui| {
                                        if primary_icon_button(
                                            ui,
                                            Icon::Check,
                                            if state.busy { "Signing in..." } else { "Log in" },
                                        )
                                        .clicked()
                                        {
                                            do_login = true;
                                        }
                                    });
                                    if do_login {
                                        action = Some(SiteSelectorAction::LoginWithPassword {
                                            site_url: cfg.canonical_url().to_string(),
                                            site_name: cfg.sitename.clone(),
                                            username: state.username.clone(),
                                            password: state.password.clone(),
                                        });
                                    }
                                    if state.busy {
                                        ui.spinner();
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .link(
                                                RichText::new("Use SSO / Token")
                                                    .size(12.0)
                                                    .color(MOODLE_BLUE),
                                            )
                                            .clicked()
                                        {
                                            state.show_token_mode = true;
                                        }
                                    });
                                });
                            } else {
                                ui.label(
                                    RichText::new(
                                        "Sign in via your browser SSO or paste your Moodle Mobile security token.",
                                    )
                                    .size(12.5)
                                    .color(pal.text_secondary),
                                );
                                ui.add_space(8.0);
                                ui.horizontal(|ui| {
                                    if secondary_icon_button(
                                        ui,
                                        pal,
                                        Icon::ExternalLink,
                                        "Browser SSO",
                                    )
                                    .clicked()
                                    {
                                        let url = MoodleClient::build_sso_launch_url(&cfg);
                                        let _ = open::that(url);
                                    }
                                    if secondary_icon_button(
                                        ui,
                                        pal,
                                        Icon::ExternalLink,
                                        "Security Keys",
                                    )
                                    .clicked()
                                    {
                                        let url =
                                            format!("{}/user/managetoken.php", cfg.canonical_url());
                                        let _ = open::that(url);
                                    }
                                });

                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new("Moodle Mobile Service Token")
                                        .size(12.0)
                                        .strong()
                                        .color(pal.text_secondary),
                                );
                                ui.add_sized(
                                    [ui.available_width(), 34.0],
                                    TextEdit::singleline(&mut state.manual_token)
                                        .hint_text("Paste 32-character token")
                                        .margin(Margin::symmetric(10, 7)),
                                );

                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    ui.add_enabled_ui(
                                        !state.busy && !state.manual_token.trim().is_empty(),
                                        |ui| {
                                            if primary_icon_button(
                                                ui,
                                                Icon::Check,
                                                "Connect with Token",
                                            )
                                            .clicked()
                                            {
                                                action = Some(SiteSelectorAction::LoginWithToken {
                                                    site_url: cfg.canonical_url().to_string(),
                                                    site_name: cfg.sitename.clone(),
                                                    token: state.manual_token.trim().to_string(),
                                                });
                                            }
                                        },
                                    );
                                    if !sso_primary
                                        && secondary_icon_button(
                                            ui,
                                            pal,
                                            Icon::ArrowLeft,
                                            "Password login",
                                        )
                                        .clicked()
                                    {
                                        state.show_token_mode = false;
                                    }
                                    if state.busy {
                                        ui.spinner();
                                    }
                                });
                            }

                            if let Some(err) = &state.error_message {
                                ui.add_space(10.0);
                                error_box(ui, err);
                            }
                        });
                    }
                },
            );
            ui.add_space(28.0);
        });
    });

    action
}

fn error_box(ui: &mut Ui, message: &str) {
    Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(202, 49, 32, 24))
        .stroke(Stroke::new(1.0_f32, MOODLE_RED))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(message).color(MOODLE_RED).size(12.5));
        });
}
