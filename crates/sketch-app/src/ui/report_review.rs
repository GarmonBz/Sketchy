//! Full-window Appraise-It Pro Review report view (Windows).
//!
//! `Guide` remains the single owner of the report session, rendered preview,
//! area proposal and send state. This module only renders that state and
//! emits the existing `GuideMsg` actions, keeping the help article separate.

use iced::widget::{column, container, image, opaque, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, Element, Length, Size};

use crate::guide::{Guide, GuideMsg};
use crate::ui::dialogs::check_row;
use crate::ui::fonts::{BARLOW, BARLOW_MEDIUM, BARLOW_SEMIBOLD, BSC_MEDIUM};
use crate::ui::kit;
use crate::ui::layout::SizeClass;
use crate::ui::tokens::{
    self, Density, RADIUS_CONTROL, RADIUS_TILE, SPACE_2, SPACE_3, SPACE_4, TEXT_11, TEXT_12,
    TEXT_13, TEXT_14, TEXT_16,
};
use crate::{App, Message};

fn gm(msg: GuideMsg) -> Message {
    Message::Guide(msg)
}

fn caption(label: impl Into<String>) -> Element<'static, Message> {
    text(label.into())
        .font(BARLOW_MEDIUM)
        .size(TEXT_11)
        .color(tokens::muted())
        .into()
}

fn body(label: impl Into<String>) -> Element<'static, Message> {
    text(label.into())
        .font(BARLOW)
        .size(TEXT_12)
        .color(tokens::text())
        .into()
}

fn panel_box<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(SPACE_3)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tokens::panel())),
            border: Border {
                color: tokens::rule(),
                width: 1.0,
                radius: RADIUS_TILE.into(),
            },
            ..container::Style::default()
        })
        .into()
}

pub fn layer<'a>(
    app: &'a App,
    win: Size,
    size_class: SizeClass,
    d: Density,
) -> Option<Element<'a, Message>> {
    let guide = &app.guide;
    if !guide.review_open {
        return None;
    }

    let compact = size_class == SizeClass::Compact || win.width < 760.0;
    let header = header(app, guide, d);
    let left = preview_pane(guide, d);
    let right = changes_pane(guide, d);
    let body: Element<'a, Message> = if compact {
        scrollable(
            column![container(left).height(380), container(right).height(420)]
                .spacing(SPACE_3)
                .width(Length::Fill),
        )
        .height(Length::Fill)
        .into()
    } else {
        row![
            container(left).width(Length::FillPortion(3)),
            container(right).width(Length::FillPortion(2)),
        ]
        .spacing(SPACE_3)
        .height(Length::Fill)
        .into()
    };

    let footer = footer(guide, d, win.width >= 900.0);
    let content = column![header, kit::divider(), body, kit::divider(), footer]
        .spacing(SPACE_3)
        .padding(SPACE_4)
        .width(Length::Fill)
        .height(Length::Fill);

    Some(opaque(
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(tokens::canvas())),
                ..container::Style::default()
            }),
    ))
}

fn header<'a>(app: &'a App, guide: &'a Guide, d: Density) -> Element<'a, Message> {
    let mut left = row![
        kit::text_button("Back to sketch", Some(gm(GuideMsg::Close)), d),
        Space::new().width(SPACE_2),
        text("Review report")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_16)
            .color(tokens::text()),
    ]
    .spacing(SPACE_2)
    .align_y(Alignment::Center);

    let connection = if guide.report_busy {
        "Working...".to_owned()
    } else if guide.report_target.is_some() {
        "Connected".to_owned()
    } else {
        "Not connected".to_owned()
    };
    left = left.push(
        container(text(connection).font(BSC_MEDIUM).size(TEXT_11).color(
            if guide.report_target.is_some() {
                tokens::ready()
            } else {
                tokens::muted()
            },
        ))
        .padding([2, 8])
        .style(|_| container::Style {
            background: Some(Background::Color(tokens::canvas())),
            border: Border {
                color: tokens::rule(),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        }),
    );

    let mut right = row![].spacing(SPACE_2).align_y(Alignment::Center);
    if let Some(report) = &guide.report_target {
        right = right.push(
            text(report.sketch_destination())
                .font(BARLOW_MEDIUM)
                .size(TEXT_12)
                .color(tokens::text()),
        );
    }
    if guide.report_target.is_some() {
        right = right.push(kit::text_button(
            "Change report",
            (!guide.report_busy).then_some(gm(GuideMsg::CheckReport)),
            d,
        ));
    } else {
        right = right.push(kit::primary_button(
            "Check open report",
            (!guide.report_busy).then_some(gm(GuideMsg::CheckReport)),
            d,
        ));
    }

    let _ = app;
    row![left, Space::new().width(Length::Fill), right]
        .spacing(SPACE_2)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

fn preview_pane<'a>(guide: &'a Guide, d: Density) -> Element<'a, Message> {
    if guide.sketch_preview.is_empty() {
        let mut col = column![text("Sketch preview")
            .font(BARLOW_SEMIBOLD)
            .size(TEXT_14)
            .color(tokens::text()),]
        .spacing(SPACE_2)
        .width(Length::Fill);

        if let Some(status) = &guide.report_status {
            col = col.push(body(status.clone()));
        }
        if guide.report_target.is_some() && !guide.report_busy {
            col = col.push(kit::primary_button(
                "Preview sketch",
                Some(gm(GuideMsg::PreviewSketch)),
                d,
            ));
        } else if guide.report_busy {
            col = col.push(body("Rendering sketch pages..."));
        }
        return panel_box(col);
    }

    let count = guide.sketch_preview.len();
    let index = guide.review_page.min(count - 1);
    let (number, handle) = &guide.sketch_preview[index];
    let page_label = guide
        .floors
        .get(index)
        .map(|(name, _)| name.clone())
        .unwrap_or_else(|| format!("Sketch page {number}"));

    let controls: Element<'a, Message> = if count == 2
        && guide.floors.len() == 2
        && !matches!(d, Density::Touch)
        && guide
            .floors
            .iter()
            .all(|(name, _)| name.chars().count() <= 14)
    {
        kit::segmented(
            guide
                .floors
                .iter()
                .enumerate()
                .map(|(i, (name, _))| kit::Segment {
                    label: name,
                    selected: index == i,
                    focused: false,
                    on_press: Some(gm(GuideMsg::ReviewPage(i))),
                })
                .collect(),
            d,
        )
    } else {
        row![
            kit::text_button(
                "Previous page",
                index.checked_sub(1).map(|i| gm(GuideMsg::ReviewPage(i))),
                d,
            ),
            text(page_label)
                .font(BARLOW_SEMIBOLD)
                .size(TEXT_13)
                .color(tokens::text()),
            text(format!(
                "{count} nonblank page{}",
                if count == 1 { "" } else { "s" }
            ))
            .font(BSC_MEDIUM)
            .size(TEXT_11)
            .color(tokens::muted()),
            Space::new().width(Length::Fill),
            kit::text_button(
                "Next page",
                (index + 1 < count).then_some(gm(GuideMsg::ReviewPage(index + 1))),
                d,
            ),
        ]
        .spacing(SPACE_2)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
    };

    let page = container(
        image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced::ContentFit::Contain),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(SPACE_3)
    .style(|_| container::Style {
        background: Some(Background::Color(iced::Color::WHITE)),
        border: Border {
            color: tokens::rule(),
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..container::Style::default()
    });

    let pos = row![
        text(format!("Page {} of {count}", index + 1))
            .font(BARLOW_MEDIUM)
            .size(TEXT_12)
            .color(tokens::muted()),
        Space::new().width(Length::Fill),
        body("All nonblank pages will be appended."),
    ]
    .spacing(SPACE_2)
    .align_y(Alignment::Center);
    panel_box(
        column![
            text("Sketch images")
                .font(BARLOW_SEMIBOLD)
                .size(TEXT_16)
                .color(tokens::text()),
            page,
            controls,
            pos
        ]
        .spacing(SPACE_2)
        .width(Length::Fill)
        .height(Length::Fill),
    )
}

fn field_table(preview: &crate::appraise_it::AreaTransfer) -> Element<'static, Message> {
    let mut table = column![
        row![
            container(caption("FIELD")).width(Length::FillPortion(5)),
            container(caption("CURRENT"))
                .width(Length::FillPortion(3))
                .align_x(Alignment::End),
            container(caption("PROPOSED"))
                .width(Length::FillPortion(3))
                .align_x(Alignment::End)
        ]
        .spacing(SPACE_2),
        kit::divider()
    ]
    .spacing(SPACE_2);
    for (field, current, proposed) in preview.changes() {
        let current = if current.is_empty() {
            "blank".to_owned()
        } else if current.bytes().all(|c| c.is_ascii_digit()) {
            format!("{} sf", crate::format::group_thousands(current))
        } else {
            format!("{current} sf")
        };
        table = table.push(
            row![
                text(field)
                    .font(BARLOW_MEDIUM)
                    .size(TEXT_13)
                    .color(tokens::text())
                    .width(Length::FillPortion(5)),
                text(current)
                    .font(BARLOW)
                    .size(TEXT_13)
                    .color(tokens::muted())
                    .width(Length::FillPortion(3))
                    .align_x(Alignment::End),
                text(format!(
                    "{} sf",
                    crate::format::group_thousands(&proposed.to_string())
                ))
                .font(BARLOW_SEMIBOLD)
                .size(TEXT_13)
                .color(tokens::ready())
                .width(Length::FillPortion(3))
                .align_x(Alignment::End)
            ]
            .spacing(SPACE_2),
        );
    }
    container(table)
        .width(Length::Fill)
        .padding(SPACE_3)
        .style(|_| container::Style {
            background: Some(Background::Color(tokens::canvas())),
            border: Border {
                radius: RADIUS_CONTROL.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
}

fn changes_pane<'a>(guide: &'a Guide, d: Density) -> Element<'a, Message> {
    let count = guide.sketch_preview.len();
    let mut col = column![text("What will change")
        .font(BARLOW_SEMIBOLD)
        .size(20)
        .color(tokens::text())]
    .spacing(SPACE_3)
    .width(Length::Fill);
    if let Some(report) = &guide.report_target {
        col = col
            .push(caption("DESTINATION"))
            .push(body(report.summary()));
    } else {
        col = col.push(body(
            "Open an editable report in Appraise-It Pro and check the destination.",
        ));
    }
    if count == 0 {
        col = col.push(body("No sketch pages previewed yet."));
    } else {
        col = col
            .push(
                text(format!(
                    "Append {count} sketch image{}",
                    if count == 1 { "" } else { "s" }
                ))
                .font(BARLOW_SEMIBOLD)
                .size(TEXT_16)
                .color(tokens::text()),
            )
            .push(body("Existing images will stay in the report."))
            .push(kit::divider());
        match &guide.area_preview {
            Some(Ok(preview))=>{
                col=col.push(body(preview.destination())).push(check_row("Include area totals",guide.include_areas,|v|gm(GuideMsg::IncludeAreas(v)),d));
                if guide.include_areas {
                    let changes=preview.changes().count();
                    col=col.push(text(format!("{changes} area field{} will be written. Other fields will stay unchanged.",if changes==1 {""} else {"s"})).font(BARLOW_MEDIUM).size(TEXT_13).color(tokens::tape()));
                    col=col.push(field_table(preview));
                } else {
                    col=col.push(body("Images only. Existing area fields will stay unchanged."));
                }
            }
            Some(Err(reason))=>col=col.push(body(format!("Area totals unavailable. {reason} Send sketch images or enter totals manually in Appraise-It Pro."))),
            None=>col=col.push(body("This report accepts images only. Enter totals manually in Appraise-It Pro.")),
        }
        if !guide.floors.is_empty() {
            col = col
                .push(kit::divider())
                .push(caption("SKETCH GLA / ALL PAGES"));
            let mut total = 0.0;
            for (name, area) in &guide.floors {
                total += area;
                col = col.push(
                    row![
                        text(name)
                            .font(BARLOW_MEDIUM)
                            .size(TEXT_14)
                            .color(tokens::muted())
                            .width(Length::Fill),
                        text(crate::format::Units::default().area(*area))
                            .font(BARLOW_MEDIUM)
                            .size(TEXT_14)
                            .color(tokens::text())
                    ]
                    .spacing(SPACE_2),
                );
            }
            col = col.push(row![
                text("Total")
                    .font(BARLOW_SEMIBOLD)
                    .size(TEXT_16)
                    .color(tokens::text())
                    .width(Length::Fill),
                text(crate::format::Units::default().area(total))
                    .font(BARLOW_SEMIBOLD)
                    .size(TEXT_16)
                    .color(tokens::link())
            ]);
        }
    }
    panel_box(
        scrollable(col.padding([0, 8]))
            .id("report-review-list")
            .height(Length::Fill),
    )
}

fn footer<'a>(guide: &'a Guide, d: Density, wide: bool) -> Element<'a, Message> {
    let count = guide.sketch_preview.len();
    let can_send = !guide.report_busy && guide.report_target.is_some() && count > 0;
    let send_label = if guide.include_areas {
        "Send sketch and area totals"
    } else {
        "Send sketch images"
    };
    row![
        container(if wide {
            body("Review the result in Appraise-It Pro and save the report there.")
        } else {
            Space::new().into()
        })
        .width(Length::Fill),
        kit::text_button("Cancel", Some(gm(GuideMsg::Close)), d),
        text(format!(
            "{} image{}",
            count,
            if count == 1 { "" } else { "s" }
        ))
        .font(BSC_MEDIUM)
        .size(TEXT_12)
        .color(tokens::muted()),
        kit::primary_button(send_label, can_send.then_some(gm(GuideMsg::SendSketch)), d,),
    ]
    .spacing(SPACE_3)
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .into()
}
