use egui::{Align, Color32, ComboBox, CornerRadius, Frame, Layout, Margin, RichText, Slider, Stroke, Ui};

use crate::api::SiteInfo;
use crate::core::{
    AppIdentity, AppSettings, ReleaseChannel, SavedAccount, UpdateRelease, UpdateStatus,
};

use super::icons::Icon;
use super::theme::{
    action_button, avatar_circle, compact_card_frame, format_filesize, initials_from_name,
    moodle_checkbox, pill_badge, primary_icon_button, secondary_button, secondary_icon_button,
    styled_text_input, MoodlePalette, MOODLE_BLUE, MOODLE_GREEN, MOODLE_ORANGE, MOODLE_RED,
};

pub enum MoreAction {
    SaveSettings,
    ToggleAutostart(bool),
    ChangeUpdateChannel(ReleaseChannel),
    SendTestNotification,
    CheckForUpdates,
    DownloadUpdate(UpdateRelease),
    LaunchDownloadedUpdate(std::path::PathBuf),
    SwitchAccount(String),
    AddNewEnvironment,
    OpenDownloadsFolder,
    ClearCache,
    SignOut,
    QuitApp,
}

#[allow(clippy::too_many_arguments)]
pub fn render_more_view(
    ui: &mut Ui,
    pal: &MoodlePalette,
    site_info: &SiteInfo,
    active_account: &SavedAccount,
    all_accounts: &[SavedAccount],
    settings: &mut AppSettings,
    os_toasts_enabled: bool,
    update_status: &UpdateStatus,
    available_releases: &[UpdateRelease],
    selected_release_tag: &mut String,
) -> Option<MoreAction> {
    let mut action = None;
    let mut settings_changed = false;

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(
            RichText::new("More & Settings")
                .size(21.0)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(12.0);

        let avail = ui.available_width();
        if avail >= 920.0 {
            ui.columns(2, |cols| {
                // Left column: Profile + Moodle Environments + Software Updates
                render_profile_card(&mut cols[0], pal, site_info, active_account);
                cols[0].add_space(12.0);
                if let Some(a) =
                    render_accounts_card(&mut cols[0], pal, active_account, all_accounts)
                {
                    action = Some(a);
                }
                cols[0].add_space(12.0);
                if let Some(a) = render_updates_card(
                    &mut cols[0],
                    pal,
                    settings,
                    update_status,
                    available_releases,
                    selected_release_tag,
                    &mut settings_changed,
                ) {
                    action = Some(a);
                }

                // Right column: Notifications & Tray + Appearance & Storage
                if let Some(a) = render_notifications_card(
                    &mut cols[1],
                    pal,
                    settings,
                    os_toasts_enabled,
                    &mut settings_changed,
                ) {
                    action = Some(a);
                }
                cols[1].add_space(12.0);
                if let Some(a) =
                    render_appearance_card(&mut cols[1], pal, settings, &mut settings_changed)
                {
                    action = Some(a);
                }
            });
        } else {
            render_profile_card(ui, pal, site_info, active_account);
            ui.add_space(10.0);
            if let Some(a) = render_accounts_card(ui, pal, active_account, all_accounts) {
                action = Some(a);
            }
            ui.add_space(10.0);
            if let Some(a) =
                render_notifications_card(ui, pal, settings, os_toasts_enabled, &mut settings_changed)
            {
                action = Some(a);
            }
            ui.add_space(10.0);
            if let Some(a) = render_updates_card(
                ui,
                pal,
                settings,
                update_status,
                available_releases,
                selected_release_tag,
                &mut settings_changed,
            ) {
                action = Some(a);
            }
            ui.add_space(10.0);
            if let Some(a) = render_appearance_card(ui, pal, settings, &mut settings_changed) {
                action = Some(a);
            }
        }
    });

    if settings_changed && action.is_none() {
        action = Some(MoreAction::SaveSettings);
    }

    action
}

fn render_profile_card(
    ui: &mut Ui,
    pal: &MoodlePalette,
    site_info: &SiteInfo,
    active_account: &SavedAccount,
) {
    compact_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let row_w = ui.available_width();

        // Top row: avatar + identity on the left, Open Site button cleanly right-aligned
        ui.allocate_ui_with_layout(
            egui::Vec2::new(row_w, 46.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                avatar_circle(
                    ui,
                    &initials_from_name(&active_account.fullname),
                    MOODLE_ORANGE,
                    44.0,
                );
                ui.add_space(10.0);

                let text_w = (row_w - 44.0 - 10.0 - 116.0).max(120.0);
                ui.allocate_ui_with_layout(
                    egui::Vec2::new(text_w, 44.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&active_account.fullname)
                                    .size(16.0)
                                    .strong()
                                    .color(pal.text_primary),
                            )
                            .truncate(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "@{} · {}",
                                    active_account.username, active_account.site_name
                                ))
                                .size(12.5)
                                .color(pal.text_secondary),
                            )
                            .truncate(),
                        );
                    },
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_icon_button(ui, pal, Icon::ExternalLink, "Open Site").clicked() {
                        let _ = open::that(&active_account.site_url);
                    }
                });
            },
        );

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        // Bottom metadata row: site URL on the left, compact Moodle release pill on the right
        ui.allocate_ui_with_layout(
            egui::Vec2::new(ui.available_width(), 22.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(&active_account.site_url)
                        .size(11.5)
                        .color(pal.text_muted),
                );
                if !site_info.release.is_empty() {
                    let short_release = site_info
                        .release
                        .split(" (")
                        .next()
                        .unwrap_or(&site_info.release)
                        .trim();
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let badge_resp = ui.horizontal(|ui| {
                            pill_badge(
                                ui,
                                &format!("Moodle {short_release}"),
                                Color32::from_rgba_unmultiplied(46, 133, 64, 28),
                                MOODLE_GREEN,
                            );
                        });
                        if short_release != site_info.release.trim() {
                            badge_resp
                                .response
                                .on_hover_text(format!("Moodle {}", site_info.release));
                        }
                    });
                }
            },
        );
    });
}

fn render_accounts_card(
    ui: &mut Ui,
    pal: &MoodlePalette,
    active_account: &SavedAccount,
    all_accounts: &[SavedAccount],
) -> Option<MoreAction> {
    let mut action = None;

    compact_card_frame(pal).show(ui, |ui| {
        let card_w = ui.available_width();
        ui.set_min_width(card_w);
        ui.set_max_width(card_w);
        ui.allocate_ui_with_layout(
            egui::Vec2::new(ui.available_width(), 30.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new("Moodle Environments & Accounts")
                        .size(14.5)
                        .strong()
                        .color(pal.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_icon_button(ui, Icon::Plus, "Connect Site").clicked() {
                        action = Some(MoreAction::AddNewEnvironment);
                    }
                });
            },
        );
        ui.add_space(10.0);

        for (idx, acc) in all_accounts.iter().enumerate() {
            let is_curr = acc.id == active_account.id;
            Frame::NONE
                .fill(if is_curr {
                    pal.orange_soft
                } else {
                    pal.bg_subtle
                })
                .stroke(Stroke::new(
                    1.0_f32,
                    if is_curr {
                        MOODLE_ORANGE
                    } else {
                        pal.border_subtle
                    },
                ))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let inner_w = ui.available_width();
                    ui.allocate_ui_with_layout(
                        egui::Vec2::new(inner_w, 38.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let info_w = if is_curr {
                                inner_w
                            } else {
                                (inner_w - 86.0).max(140.0)
                            };
                            ui.allocate_ui_with_layout(
                                egui::Vec2::new(info_w, 38.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    ui.allocate_ui_with_layout(
                                        egui::Vec2::new(info_w, 20.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(&acc.site_name)
                                                    .size(13.5)
                                                    .strong()
                                                    .color(pal.text_primary),
                                            );
                                            if is_curr {
                                                pill_badge(
                                                    ui,
                                                    "ACTIVE",
                                                    MOODLE_ORANGE,
                                                    Color32::WHITE,
                                                );
                                            }
                                        },
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{} · {}",
                                                acc.fullname, acc.site_url
                                            ))
                                            .size(11.5)
                                            .color(pal.text_muted),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            if !is_curr {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.add(secondary_button("Switch", pal)).clicked() {
                                        action = Some(MoreAction::SwitchAccount(acc.id.clone()));
                                    }
                                });
                            }
                        },
                    );
                });
            if idx + 1 < all_accounts.len() {
                ui.add_space(6.0);
            }
        }
    });

    action
}

fn render_notifications_card(
    ui: &mut Ui,
    pal: &MoodlePalette,
    settings: &mut AppSettings,
    os_toasts_enabled: bool,
    settings_changed: &mut bool,
) -> Option<MoreAction> {
    let mut action = None;

    compact_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Desktop Notifications & Tray")
                    .size(14.5)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if secondary_icon_button(ui, pal, Icon::Bell, "Send Test Alert").clicked() {
                    action = Some(MoreAction::SendTestNotification);
                }
            });
        });
        ui.add_space(8.0);

        if !os_toasts_enabled {
            Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(202, 49, 32, 22))
                .stroke(Stroke::new(1.0_f32, MOODLE_RED))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(
                                RichText::new("Windows notifications are OFF")
                                    .size(12.0)
                                    .strong()
                                    .color(MOODLE_RED),
                            );
                            ui.label(
                                RichText::new(
                                    "Turn on Notifications in Windows Settings to see OS popups.",
                                )
                                .size(11.5)
                                .color(pal.text_secondary),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_icon_button(
                                ui,
                                pal,
                                Icon::ExternalLink,
                                "Open Settings",
                            )
                            .clicked()
                            {
                                let _ = open::that("ms-settings:notifications");
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        }

        if moodle_checkbox(
            ui,
            pal,
            &mut settings.notifications_enabled,
            "Native OS notifications for new Moodle alerts",
        ) {
            *settings_changed = true;
        }
        ui.add_space(2.0);
        if moodle_checkbox(
            ui,
            pal,
            &mut settings.message_notifications_enabled,
            "Native OS notifications for unread messages",
        ) {
            *settings_changed = true;
        }
        ui.add_space(2.0);
        if moodle_checkbox(
            ui,
            pal,
            &mut settings.deadline_reminders_enabled,
            "Remind 24h and 1h before assignment/quiz deadlines",
        ) {
            *settings_changed = true;
        }
        ui.add_space(2.0);
        if moodle_checkbox(
            ui,
            pal,
            &mut settings.close_to_tray,
            "Keep running in system tray when window is closed",
        ) {
            *settings_changed = true;
        }
        ui.add_space(2.0);
        if moodle_checkbox(
            ui,
            pal,
            &mut settings.start_on_login,
            "Launch automatically on login (minimized to tray)",
        ) {
            action = Some(MoreAction::ToggleAutostart(settings.start_on_login));
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Sync interval:")
                    .size(12.5)
                    .color(pal.text_secondary),
            );
            if ui
                .add(Slider::new(&mut settings.poll_interval_secs, 15..=300).suffix("s"))
                .changed()
            {
                *settings_changed = true;
            }
        });
    });

    action
}

fn render_appearance_card(
    ui: &mut Ui,
    pal: &MoodlePalette,
    settings: &mut AppSettings,
    settings_changed: &mut bool,
) -> Option<MoreAction> {
    let mut action = None;

    compact_card_frame(pal).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.label(
            RichText::new("Appearance & Storage")
                .size(14.5)
                .strong()
                .color(pal.text_primary),
        );
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Theme:").size(12.5).color(pal.text_secondary));
            let theme_icon = if settings.dark_mode {
                Icon::Moon
            } else {
                Icon::Sun
            };
            let theme_lbl = if settings.dark_mode {
                "Dark Mode"
            } else {
                "Light Mode"
            };
            if secondary_icon_button(ui, pal, theme_icon, theme_lbl).clicked() {
                settings.dark_mode = !settings.dark_mode;
                *settings_changed = true;
            }
        });

        ui.add_space(10.0);
        ui.label(
            RichText::new("Downloads folder")
                .size(12.0)
                .strong()
                .color(pal.text_secondary),
        );
        ui.add_space(3.0);
        ui.allocate_ui_with_layout(
            egui::Vec2::new(ui.available_width(), 30.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                let w = (ui.available_width() - 122.0).max(140.0);
                if styled_text_input(
                    ui,
                    pal,
                    &mut settings.download_dir,
                    "Choose downloads path...",
                    w,
                )
                .changed()
                {
                    *settings_changed = true;
                }
                if secondary_icon_button(ui, pal, Icon::Folder, "Open Folder").clicked() {
                    action = Some(MoreAction::OpenDownloadsFolder);
                }
            },
        );

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if secondary_icon_button(ui, pal, Icon::Trash, "Clear Cache").clicked() {
                action = Some(MoreAction::ClearCache);
            }
            if secondary_icon_button(ui, pal, Icon::Logout, "Sign Out").clicked() {
                action = Some(MoreAction::SignOut);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if action_button(
                    ui,
                    Icon::Power,
                    "Quit App",
                    MOODLE_RED,
                    Color32::from_rgb(178, 38, 24),
                    Color32::WHITE,
                    None,
                    30.0,
                )
                .clicked()
                {
                    action = Some(MoreAction::QuitApp);
                }
            });
        });
    });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_updates_card(
    ui: &mut Ui,
    pal: &MoodlePalette,
    settings: &mut AppSettings,
    update_status: &UpdateStatus,
    available_releases: &[UpdateRelease],
    selected_release_tag: &mut String,
    settings_changed: &mut bool,
) -> Option<MoreAction> {
    let mut action = None;
    let identity = AppIdentity::current();
    let is_nightly_build = identity.is_nightly();

    compact_card_frame(pal).show(ui, |ui| {
        let card_w = ui.available_width();
        ui.set_min_width(card_w);
        ui.set_max_width(card_w);
        ui.allocate_ui_with_layout(
            egui::Vec2::new(ui.available_width(), 30.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new("Software Updates")
                        .size(14.5)
                        .strong()
                        .color(pal.text_primary),
                );
                pill_badge(
                    ui,
                    if is_nightly_build { "NIGHTLY" } else { "OFFICIAL" },
                    if is_nightly_build {
                        pal.orange_soft
                    } else {
                        Color32::from_rgba_unmultiplied(46, 133, 64, 28)
                    },
                    if is_nightly_build {
                        MOODLE_ORANGE
                    } else {
                        MOODLE_GREEN
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let busy = matches!(
                        update_status,
                        UpdateStatus::Checking | UpdateStatus::Downloading { .. }
                    );
                    if ui
                        .add_enabled(!busy, secondary_button("Check Releases", pal))
                        .clicked()
                    {
                        action = Some(MoreAction::CheckForUpdates);
                    }
                });
            },
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "Installed: {} · commit {}",
                identity.version_badge(),
                identity.commit_sha()
            ))
            .size(11.5)
            .color(pal.text_muted),
        );
        ui.add_space(10.0);

        // Release channel selector (Official vs Nightly) — wraps cleanly on narrower windows
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Release track:")
                    .size(12.0)
                    .strong()
                    .color(pal.text_secondary),
            );
            for ch in [ReleaseChannel::Official, ReleaseChannel::Nightly] {
                let selected = settings.update_channel == ch;
                let fill = if selected {
                    MOODLE_ORANGE
                } else {
                    pal.bg_subtle
                };
                let fg = if selected {
                    Color32::WHITE
                } else {
                    pal.text_primary
                };
                let btn = egui::Button::new(RichText::new(ch.label()).size(11.5).color(fg).strong())
                    .fill(fill)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if selected { MOODLE_ORANGE } else { pal.border },
                    ))
                    .corner_radius(CornerRadius::same(6))
                    .min_size(egui::Vec2::new(0.0, 24.0));
                if ui.add(btn).clicked() && !selected {
                    settings.update_channel = ch;
                    action = Some(MoreAction::ChangeUpdateChannel(ch));
                }
            }
        });
        ui.add_space(6.0);

        if moodle_checkbox(
            ui,
            pal,
            &mut settings.auto_check_updates,
            "Check GitHub Releases automatically on startup",
        ) {
            *settings_changed = true;
        }
        ui.add_space(6.0);

        match update_status {
            UpdateStatus::Idle => {
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Official releases ship on demand · Nightly updates after every commit · SHA-256 verified",
                        )
                        .size(11.5)
                        .color(pal.text_muted),
                    )
                    .wrap(),
                );
            }
            UpdateStatus::Checking => {
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new("Fetching Official & Nightly releases from GitHub...")
                            .size(12.0)
                            .color(pal.text_secondary),
                    );
                });
            }
            UpdateStatus::UpToDate => {
                pill_badge(
                    ui,
                    &format!("Up to date ({})", settings.update_channel.label()),
                    Color32::from_rgba_unmultiplied(46, 133, 64, 28),
                    MOODLE_GREEN,
                );
            }
            UpdateStatus::Available(rel) => {
                Frame::NONE
                    .fill(pal.orange_soft)
                    .stroke(Stroke::new(1.0_f32, MOODLE_ORANGE))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("Update available: {}", rel.display_name))
                                    .size(13.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            if let Some(asset) = &rel.installer_asset {
                                let sz = format_filesize(asset.size as i64);
                                if !sz.is_empty() {
                                    pill_badge(ui, &sz, pal.bg_card, pal.text_secondary);
                                }
                            }
                            if let Some(date) = rel.published_at.split('T').next() {
                                if !date.is_empty() {
                                    ui.label(
                                        RichText::new(date).size(11.0).color(pal.text_muted),
                                    );
                                }
                            }
                        });

                        let highlights = rel.whats_new_items();
                        if !highlights.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("What's new:")
                                    .size(11.5)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.add_space(2.0);
                            for item in highlights {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("• {item}"))
                                            .size(11.5)
                                            .color(pal.text_secondary),
                                    )
                                    .wrap(),
                                );
                            }
                        }

                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if rel.installer_asset.is_some()
                                && primary_icon_button(ui, Icon::Download, "Download & Install")
                                    .clicked()
                            {
                                action = Some(MoreAction::DownloadUpdate(rel.clone()));
                            }
                            if !rel.html_url.is_empty()
                                && secondary_icon_button(
                                    ui,
                                    pal,
                                    Icon::ExternalLink,
                                    "Release Notes",
                                )
                                .clicked()
                            {
                                let _ = open::that(&rel.html_url);
                            }
                        });
                    });
            }
            UpdateStatus::Downloading { version, filename } => {
                Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(15, 108, 191, 18))
                    .stroke(Stroke::new(1.0_f32, MOODLE_BLUE))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        let box_w = ui.available_width();
                        ui.set_min_width(box_w);
                        ui.set_max_width(box_w);
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.vertical(|ui| {
                                ui.set_max_width((box_w - 32.0).max(120.0));
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("Downloading {version}..."))
                                            .size(12.0)
                                            .strong()
                                            .color(MOODLE_BLUE),
                                    )
                                    .wrap(),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("{filename} · SHA-256 verified"))
                                            .size(11.0)
                                            .color(pal.text_secondary),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                    });
            }
            UpdateStatus::Downloaded {
                version,
                path,
                sha256_verified,
            } => {
                Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(46, 133, 64, 22))
                    .stroke(Stroke::new(1.0_f32, MOODLE_GREEN))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("{version} ready to install"))
                                    .size(12.5)
                                    .strong()
                                    .color(MOODLE_GREEN),
                            );
                            if *sha256_verified {
                                pill_badge(
                                    ui,
                                    "SHA-256 Verified",
                                    Color32::from_rgba_unmultiplied(46, 133, 64, 34),
                                    MOODLE_GREEN,
                                );
                            }
                        });
                        ui.add_space(6.0);
                        if primary_icon_button(ui, Icon::ExternalLink, "Launch Installer").clicked()
                        {
                            action = Some(MoreAction::LaunchDownloadedUpdate(path.clone()));
                        }
                    });
            }
            UpdateStatus::Error(err) => {
                ui.add(egui::Label::new(RichText::new(err).size(11.5).color(MOODLE_RED)).wrap());
            }
        }

        // Interactive Version Selector: pick any Official or Nightly release to install/switch to
        if !available_releases.is_empty() {
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
            ui.label(
                RichText::new("Install or Switch to a Specific Version")
                    .size(12.0)
                    .strong()
                    .color(pal.text_secondary),
            );
            ui.add_space(4.0);

            if selected_release_tag.is_empty()
                || !available_releases
                    .iter()
                    .any(|r| r.tag_name == *selected_release_tag)
            {
                *selected_release_tag = available_releases[0].tag_name.clone();
            }

            let chosen = available_releases
                .iter()
                .find(|r| r.tag_name == *selected_release_tag)
                .unwrap_or(&available_releases[0]);

            let busy = matches!(update_status, UpdateStatus::Downloading { .. });
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("release_version_picker")
                    .selected_text(&chosen.display_name)
                    .width(210.0)
                    .show_ui(ui, |ui| {
                        for rel in available_releases {
                            let date_suffix = rel
                                .published_at
                                .split('T')
                                .next()
                                .filter(|d| !d.is_empty())
                                .map(|d| format!(" ({d})"))
                                .unwrap_or_default();
                            ui.selectable_value(
                                selected_release_tag,
                                rel.tag_name.clone(),
                                format!("{}{}", rel.display_name, date_suffix),
                            );
                        }
                    });

                if !busy
                    && chosen.installer_asset.is_some()
                    && secondary_icon_button(ui, pal, Icon::Download, "Install Selected").clicked()
                {
                    action = Some(MoreAction::DownloadUpdate(chosen.clone()));
                }
                if !chosen.html_url.is_empty()
                    && secondary_icon_button(ui, pal, Icon::ExternalLink, "Notes").clicked()
                {
                    let _ = open::that(&chosen.html_url);
                }
            });
        }
    });

    action
}
