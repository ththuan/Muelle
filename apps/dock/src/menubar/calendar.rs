//! Perpetual calendar popup (lịch vạn niên) under the menu-bar clock.
//!
//! Shows the Gregorian month grid with the Vietnamese lunar day in each cell,
//! and the selected day's lunar date and Can Chi cycle underneath. Navigation
//! is limited to a range where the astronomical lunar conversion is reliable.

use std::sync::PoisonError;

use anyhow::Result;
use chrono::{Datelike, Days, Local, NaiveDate};
use muelle_core::lunar;
use windows::{
    UI::{Color, Composition::VisualCollection},
    Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
    core::Interface,
};

use super::{
    Island, IslandAction, IslandGeometry, Look, MenuBar, add_panel_text, add_rounded_box,
    add_visual, rgba,
};
use crate::{
    gfx::{Gfx, Ink},
    strings,
};

pub(super) const CALENDAR_WIDTH: f32 = 388.0;
pub(super) const CALENDAR_HEIGHT: f32 = 466.0;

const PADDING: f32 = 18.0;
const HEADER_TOP: f32 = 13.0;
const WEEKDAY_TOP: f32 = 47.0;
const GRID_TOP: f32 = 66.0;
const ROW_HEIGHT: f32 = 44.0;
const DIVIDER_Y: f32 = 338.0;
const DETAIL_SOLAR_TOP: f32 = 350.0;
const DETAIL_LUNAR_TOP: f32 = 375.0;
const DETAIL_CANCHI_TOP: f32 = 396.0;
const FOOTER_TOP: f32 = 424.0;

const MIN_YEAR: i32 = 1900;
const MAX_YEAR: i32 = 2100;
const MIN_MONTH_INDEX: i64 = MIN_YEAR as i64 * 12;
const MAX_MONTH_INDEX: i64 = MAX_YEAR as i64 * 12 + 11;

/// The month shown in the calendar popup and the day selected in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CalendarState {
    pub(super) year: i32,
    pub(super) month: u32,
    pub(super) selected_day: u32,
}

impl CalendarState {
    pub(super) fn today() -> Self {
        let today = Local::now().date_naive();
        Self::from_date(today)
    }

    fn from_date(date: NaiveDate) -> Self {
        Self {
            year: date.year().clamp(MIN_YEAR, MAX_YEAR),
            month: date.month(),
            selected_day: date.day(),
        }
    }

    fn month_index(&self) -> i64 {
        i64::from(self.year) * 12 + i64::from(self.month) - 1
    }

    fn set_month_index(&mut self, index: i64) {
        let index = index.clamp(MIN_MONTH_INDEX, MAX_MONTH_INDEX);
        self.year = index.div_euclid(12) as i32;
        self.month = (index.rem_euclid(12) + 1) as u32;
        self.selected_day = self
            .selected_day
            .clamp(1, days_in_month(self.year, self.month));
    }

    pub(super) fn shift_month(&mut self, delta: i32) {
        let index = self.month_index() + i64::from(delta);
        self.set_month_index(index);
    }

    pub(super) fn select(&mut self, year: i32, month: u32, day: u32) {
        let year = year.clamp(MIN_YEAR, MAX_YEAR);
        let index = (i64::from(year) * 12 + i64::from(month.clamp(1, 12)) - 1)
            .clamp(MIN_MONTH_INDEX, MAX_MONTH_INDEX);
        self.year = index.div_euclid(12) as i32;
        self.month = (index.rem_euclid(12) + 1) as u32;
        self.selected_day = day.clamp(1, days_in_month(self.year, self.month));
    }
}

/// What the rendered calendar needs: the shared popup state plus today's
/// local date, so a day rollover redraws the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CalendarView {
    pub(super) year: i32,
    pub(super) month: u32,
    pub(super) selected_day: u32,
    pub(super) today: (i32, u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CalendarAction {
    PrevYear,
    PrevMonth,
    NextMonth,
    NextYear,
    Today,
    Notifications,
    SelectDay { year: i32, month: u32, day: u32 },
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        _ => 28,
    }
}

fn accent(light: bool) -> Color {
    if light {
        rgba(0, 103, 192, 255)
    } else {
        rgba(64, 140, 255, 255)
    }
}

fn accent_soft(light: bool) -> Color {
    if light {
        rgba(0, 103, 192, 28)
    } else {
        rgba(100, 160, 255, 36)
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Centered calendar labels choose typography, placement and emphasis together"
)]
fn centered_text(
    gfx: &Gfx,
    layers: &VisualCollection,
    value: &str,
    center_x: f32,
    top: f32,
    scale: f32,
    font_size: f32,
    bold: bool,
    ink: Ink,
    opacity: f32,
) -> Result<()> {
    let label = gfx.text_brush_sized(value, scale, font_size, bold, ink)?;
    let visual = add_visual(
        &gfx.compositor,
        layers,
        &label.brush.cast()?,
        center_x - label.width / 2.0,
        top,
        label.width,
        label.height,
    )?;
    if opacity < 1.0 {
        visual.SetOpacity(opacity)?;
    }
    Ok(())
}

impl MenuBar {
    /// Opens the perpetual calendar under the clock, starting at today.
    pub(super) fn open_calendar_panel(&mut self, gfx: &Gfx) -> Result<()> {
        self.panel = Some(Island::Calendar);
        {
            let mut state = self
                .calendar_state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *state = CalendarState::today();
        }
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.hwnd,
            dwHoverTime: 0,
        };
        // SAFETY: `track` describes our live window.
        unsafe { TrackMouseEvent(&mut track)? };
        self.refresh(gfx)
    }

    pub(super) fn calendar_view(&self) -> CalendarView {
        let state = *self
            .calendar_state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let today = Local::now().date_naive();
        CalendarView {
            year: state.year,
            month: state.month,
            selected_day: state.selected_day,
            today: (today.year(), today.month(), today.day()),
        }
    }

    pub(super) fn handle_calendar_action(&mut self, action: CalendarAction) {
        let mut state = self
            .calendar_state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match action {
            CalendarAction::PrevYear => state.shift_month(-12),
            CalendarAction::PrevMonth => state.shift_month(-1),
            CalendarAction::NextMonth => state.shift_month(1),
            CalendarAction::NextYear => state.shift_month(12),
            CalendarAction::Today => *state = CalendarState::today(),
            CalendarAction::SelectDay { year, month, day } => state.select(year, month, day),
            // Handled by the click path, which opens the notification center.
            CalendarAction::Notifications => {}
        }
    }

    pub(super) fn draw_calendar_panel(
        &mut self,
        gfx: &Gfx,
        content: &VisualCollection,
        geometry: IslandGeometry,
        look: &Look,
    ) -> Result<()> {
        let c = &gfx.compositor;
        let scale = geometry.scale;
        let px = |logical: f32| geometry.px(logical);
        let ink = geometry.ink();
        let light = geometry.light;
        let text = strings::text();
        let view = look.calendar;

        let pad = px(PADDING);
        let inner_width = (geometry.width - 2.0 * pad).max(1.0);
        let column_width = inner_width / 7.0;

        // Header: month/year on the left, four navigation buttons on the right.
        let button_size = px(26.0);
        let button_gap = px(4.0);
        let button_top = px(HEADER_TOP);
        let nav_left = geometry.width - pad - 4.0 * button_size - 3.0 * button_gap;
        for (index, (symbol, action)) in [
            ("«", CalendarAction::PrevYear),
            ("‹", CalendarAction::PrevMonth),
            ("›", CalendarAction::NextMonth),
            ("»", CalendarAction::NextYear),
        ]
        .into_iter()
        .enumerate()
        {
            let x = nav_left + index as f32 * (button_size + button_gap);
            add_rounded_box(
                c,
                content,
                x,
                button_top,
                button_size,
                button_size,
                px(9.0),
                geometry.control_fill(),
                Some(geometry.border()),
            )?;
            let label = gfx.text_brush_sized(symbol, scale, 15.0, true, ink)?;
            add_visual(
                c,
                content,
                &label.brush.cast()?,
                x + (button_size - label.width) / 2.0,
                button_top + (button_size - label.height) / 2.0,
                label.width,
                label.height,
            )?;
            self.island_hits.push(geometry.hit(
                x,
                button_top,
                button_size,
                button_size,
                IslandAction::Calendar(action),
            ));
        }
        let title = format!(
            "{} {}/{}",
            text.calendar_month, view.month, view.year
        );
        let title_max = (nav_left - px(8.0) - pad).max(px(40.0));
        let title_label = gfx.text_brush_fitted(&title, scale, 15.0, true, ink, title_max)?;
        add_visual(
            c,
            content,
            &title_label.brush.cast()?,
            pad,
            button_top + (button_size - title_label.height) / 2.0,
            title_label.width,
            title_label.height,
        )?;

        // Weekday initials, Monday through Sunday.
        for (index, label) in text.calendar_weekdays.iter().enumerate() {
            let center_x = pad + (index as f32 + 0.5) * column_width;
            centered_text(
                gfx,
                content,
                *label,
                center_x,
                px(WEEKDAY_TOP),
                scale,
                10.5,
                true,
                ink,
                0.55,
            )?;
        }

        // Month grid: always six weeks so the panel height stays fixed.
        let Some(first) = NaiveDate::from_ymd_opt(view.year, view.month, 1) else {
            return Ok(());
        };
        let offset = first.weekday().num_days_from_monday();
        let Some(grid_start) = first.checked_sub_days(Days::new(u64::from(offset))) else {
            return Ok(());
        };
        let today = NaiveDate::from_ymd_opt(view.today.0, view.today.1, view.today.2);
        let selected = NaiveDate::from_ymd_opt(view.year, view.month, view.selected_day);
        let highlight_accent = accent(light);
        let today_fill = accent_soft(light);
        let grid_top = px(GRID_TOP);
        let row_height = px(ROW_HEIGHT);
        for index in 0..42_u64 {
            let Some(date) = grid_start.checked_add_days(Days::new(index)) else {
                continue;
            };
            let row = index as usize / 7;
            let column = index as usize % 7;
            let cell_x = pad + column as f32 * column_width;
            let cell_y = grid_top + row as f32 * row_height;
            let in_month = date.year() == view.year && date.month() == view.month;
            let is_today = today == Some(date);
            let is_selected = selected == Some(date);
            if is_selected {
                add_rounded_box(
                    c,
                    content,
                    cell_x + px(3.0),
                    cell_y + px(2.0),
                    (column_width - px(6.0)).max(1.0),
                    px(40.0),
                    px(10.0),
                    highlight_accent,
                    None,
                )?;
            } else if is_today {
                add_rounded_box(
                    c,
                    content,
                    cell_x + px(3.0),
                    cell_y + px(2.0),
                    (column_width - px(6.0)).max(1.0),
                    px(40.0),
                    px(10.0),
                    today_fill,
                    None,
                )?;
            }
            let solar_ink = if is_selected { Ink::Light } else { ink };
            let lunar_ink = if is_selected { Ink::Light } else { ink };
            let solar_opacity = if in_month || is_selected {
                1.0
            } else {
                0.38
            };
            let lunar_opacity = if is_selected {
                0.9
            } else if in_month {
                0.62
            } else {
                0.32
            };
            let center_x = cell_x + column_width / 2.0;
            centered_text(
                gfx,
                content,
                &date.day().to_string(),
                center_x,
                cell_y + px(4.0),
                scale,
                14.5,
                is_selected || is_today,
                solar_ink,
                solar_opacity,
            )?;
            let lunar_date = lunar::solar_to_lunar(date.day(), date.month(), date.year());
            centered_text(
                gfx,
                content,
                &lunar_date.day.to_string(),
                center_x,
                cell_y + px(23.0),
                scale,
                9.5,
                false,
                lunar_ink,
                lunar_opacity,
            )?;
            self.island_hits.push(geometry.hit(
                cell_x,
                cell_y,
                column_width,
                row_height,
                IslandAction::Calendar(CalendarAction::SelectDay {
                    year: date.year(),
                    month: date.month(),
                    day: date.day(),
                }),
            ));
        }

        // Divider between the grid and the selected day's details.
        add_visual(
            c,
            content,
            &c.CreateColorBrushWithColor(geometry.border())?.cast()?,
            pad,
            px(DIVIDER_Y),
            inner_width,
            1.0,
        )?;

        if let Some(date) = selected {
            let weekday = text.calendar_weekdays[date.weekday().num_days_from_monday() as usize];
            let solar_line = format!(
                "{}, {}/{}/{}",
                weekday,
                date.day(),
                date.month(),
                date.year()
            );
            add_panel_text(
                gfx,
                content,
                &solar_line,
                pad,
                px(DETAIL_SOLAR_TOP),
                scale,
                14.0,
                true,
                ink,
                1.0,
            )?;
            let lunar_date = lunar::solar_to_lunar(date.day(), date.month(), date.year());
            let lunar_line = if lunar_date.leap {
                format!(
                    "{}: {}/{} ({})",
                    text.calendar_lunar, lunar_date.day, lunar_date.month, text.calendar_leap
                )
            } else {
                format!(
                    "{}: {}/{}",
                    text.calendar_lunar, lunar_date.day, lunar_date.month
                )
            };
            add_panel_text(
                gfx,
                content,
                &lunar_line,
                pad,
                px(DETAIL_LUNAR_TOP),
                scale,
                12.0,
                false,
                ink,
                0.9,
            )?;
            let can_chi_line = format!(
                "{} {} · {} {} · {} {}",
                text.calendar_year,
                lunar::can_chi_year(lunar_date.year),
                text.calendar_month,
                lunar::can_chi_month(lunar_date.year, lunar_date.month),
                text.calendar_day,
                lunar::can_chi_day(date.day(), date.month(), date.year()),
            );
            let label =
                gfx.text_brush_fitted(&can_chi_line, scale, 10.5, false, ink, inner_width)?;
            add_visual(
                c,
                content,
                &label.brush.cast()?,
                pad,
                px(DETAIL_CANCHI_TOP),
                label.width,
                label.height,
            )?
            .SetOpacity(0.72)?;
        }

        // Footer: jump back to today on the left, notification center on the right.
        let footer_top = px(FOOTER_TOP);
        let footer_height = px(26.0);
        let today_label = gfx.text_brush_sized(text.calendar_today, scale, 11.5, true, ink)?;
        let today_width = today_label.width + px(20.0);
        add_rounded_box(
            c,
            content,
            pad,
            footer_top,
            today_width,
            footer_height,
            px(13.0),
            geometry.control_fill(),
            Some(geometry.border()),
        )?;
        add_visual(
            c,
            content,
            &today_label.brush.cast()?,
            pad + (today_width - today_label.width) / 2.0,
            footer_top + (footer_height - today_label.height) / 2.0,
            today_label.width,
            today_label.height,
        )?;
        self.island_hits.push(geometry.hit(
            pad,
            footer_top,
            today_width,
            footer_height,
            IslandAction::Calendar(CalendarAction::Today),
        ));
        let notifications_label =
            gfx.text_brush_sized(text.calendar_notifications, scale, 11.5, true, ink)?;
        let notifications_width = notifications_label.width + px(20.0);
        let notifications_x = geometry.width - pad - notifications_width;
        add_rounded_box(
            c,
            content,
            notifications_x,
            footer_top,
            notifications_width,
            footer_height,
            px(13.0),
            geometry.control_fill(),
            Some(geometry.border()),
        )?;
        add_visual(
            c,
            content,
            &notifications_label.brush.cast()?,
            notifications_x + (notifications_width - notifications_label.width) / 2.0,
            footer_top + (footer_height - notifications_label.height) / 2.0,
            notifications_label.width,
            notifications_label.height,
        )?;
        self.island_hits.push(geometry.hit(
            notifications_x,
            footer_top,
            notifications_width,
            footer_height,
            IslandAction::Calendar(CalendarAction::Notifications),
        ));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_clamps_the_selected_day_to_each_month() {
        let mut state = CalendarState {
            year: 2024,
            month: 1,
            selected_day: 31,
        };
        state.shift_month(1);
        assert_eq!((state.year, state.month, state.selected_day), (2024, 2, 29));
        state.shift_month(-1);
        assert_eq!((state.year, state.month, state.selected_day), (2024, 1, 29));
        state.shift_month(-1);
        assert_eq!((state.year, state.month, state.selected_day), (2023, 12, 29));
        state.select(2024, 2, 31);
        assert_eq!((state.year, state.month, state.selected_day), (2024, 2, 29));
        state.select(2024, 12, 1);
        state.shift_month(12);
        assert_eq!((state.year, state.month), (2025, 12));
    }

    #[test]
    fn navigation_stays_within_the_supported_years() {
        let mut state = CalendarState {
            year: MIN_YEAR,
            month: 1,
            selected_day: 15,
        };
        state.shift_month(-1);
        assert_eq!((state.year, state.month), (MIN_YEAR, 1));
        state.shift_month(12 * (MAX_YEAR - MIN_YEAR + 1));
        assert_eq!((state.year, state.month), (MAX_YEAR, 12));
    }
}
