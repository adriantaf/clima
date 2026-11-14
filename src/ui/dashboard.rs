use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;

use crate::domain::weather::{DailyForecast, HourlyForecast, WeatherCode, WeatherForecast};
use crate::i18n::t;
use crate::ui::icons;
use crate::ui::units::DisplayOptions;

/// Maximum width of the dashboard content, in pixels.
const CONTENT_MAX_WIDTH: i32 = 1000;
/// Number of hourly entries shown in the strip and the chart.
const VISIBLE_HOURS: usize = 24;

/// Width of the chart plot margins. Shared with the click handler.
const CHART_MARGIN_LEFT: f64 = 38.0;
const CHART_MARGIN_RIGHT: f64 = 38.0;

const HERO_TONES: [&str; 6] = [
    "tone-clear",
    "tone-cloud",
    "tone-rain",
    "tone-snow",
    "tone-storm",
    "tone-fog",
];

const CACHE_STATES: [&str; 3] = ["status-fresh", "status-cached", "status-stale"];

pub struct DashboardView {
    root: gtk::ScrolledWindow,
    hero: gtk::Box,
    hero_location: gtk::Label,
    current_icon: gtk::Image,
    current_temp: gtk::Label,
    unit_label: gtk::Label,
    current_condition: gtk::Label,
    current_feels: gtk::Label,
    current_range: gtk::Label,
    cache_dot: gtk::Label,
    cache_status: gtk::Label,
    hourly_box: gtk::Box,
    wind_box: gtk::FlowBox,
    forecast_stack: gtk::Stack,
    wind_page: gtk::StackPage,
    wind_switcher: gtk::StackSwitcher,
    chart: gtk::DrawingArea,
    chart_data: Rc<RefCell<Option<WeatherForecast>>>,
    selected_hour: Rc<RefCell<usize>>,
    selected_label: gtk::Label,
    display: Rc<Cell<DisplayOptions>>,
    daily_box: gtk::Box,
    detail_humidity: gtk::Label,
    detail_wind: gtk::Label,
    detail_wind_note: gtk::Label,
    detail_pressure: gtk::Label,
    detail_uv: gtk::Label,
    detail_uv_note: gtk::Label,
    detail_visibility: gtk::Label,
    detail_sun: gtk::Label,
}

impl DashboardView {
    pub fn new() -> Rc<Self> {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 20);
        content.set_margin_top(22);
        content.set_margin_bottom(28);
        content.set_margin_start(20);
        content.set_margin_end(20);

        // ---- Hero: current conditions -------------------------------------
        let hero = gtk::Box::new(gtk::Orientation::Vertical, 14);
        hero.add_css_class("weather-hero");
        hero.add_css_class("tone-clear");

        let hero_head = gtk::Box::new(gtk::Orientation::Horizontal, 7);
        hero_head.set_halign(gtk::Align::Start);
        let pin = gtk::Image::from_icon_name("find-location-symbolic");
        pin.set_pixel_size(15);
        let hero_location = gtk::Label::new(Some(t("app.name")));
        hero_location.add_css_class("hero-location");
        hero_location.set_xalign(0.0);
        hero_head.append(&pin);
        hero_head.append(&hero_location);
        hero.append(&hero_head);

        let hero_main = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let hero_left = gtk::Box::new(gtk::Orientation::Vertical, 0);
        hero_left.set_hexpand(true);
        hero_left.set_valign(gtk::Align::Center);

        let temp_row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        let current_temp = gtk::Label::new(Some("—"));
        current_temp.add_css_class("hero-temp");
        let unit_label = gtk::Label::new(Some("°C"));
        unit_label.add_css_class("hero-unit");
        unit_label.set_valign(gtk::Align::End);
        unit_label.set_margin_bottom(18);
        temp_row.append(&current_temp);
        temp_row.append(&unit_label);
        hero_left.append(&temp_row);

        let current_condition = gtk::Label::new(Some("—"));
        current_condition.add_css_class("hero-condition");
        current_condition.set_xalign(0.0);
        current_condition.set_halign(gtk::Align::Start);
        hero_left.append(&current_condition);

        let hero_meta = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        hero_meta.set_margin_top(8);
        let current_feels =
            gtk::Label::new(Some(t("dashboard.hero.feels").replace("{}", "—").as_str()));
        current_feels.add_css_class("hero-meta");
        let current_range = gtk::Label::new(Some(
            t("dashboard.hero.range")
                .replace("{}", "—")
                .replace("{}", "—")
                .as_str(),
        ));
        current_range.add_css_class("hero-meta");
        hero_meta.append(&current_feels);
        hero_meta.append(&current_range);
        hero_left.append(&hero_meta);

        hero_main.append(&hero_left);

        let current_icon = gtk::Image::from_icon_name("weather-clear-symbolic");
        current_icon.set_pixel_size(120);
        current_icon.set_halign(gtk::Align::End);
        current_icon.set_valign(gtk::Align::Center);
        current_icon.set_margin_start(6);
        hero_main.append(&current_icon);
        hero.append(&hero_main);

        // Current-condition details live inside the hero, below the summary, so
        // the most relevant numbers share one large container.
        let divider = gtk::Separator::new(gtk::Orientation::Horizontal);
        divider.add_css_class("hero-divider");
        divider.set_margin_top(4);
        hero.append(&divider);

        let details = gtk::FlowBox::new();
        details.add_css_class("hero-details");
        details.set_selection_mode(gtk::SelectionMode::None);
        details.set_homogeneous(true);
        details.set_column_spacing(10);
        details.set_row_spacing(10);
        details.set_max_children_per_line(3);
        details.set_min_children_per_line(1);
        details.set_valign(gtk::Align::Start);

        let (humidity_tile, detail_humidity, _) = hero_detail_tile(
            "weather-showers-symbolic",
            t("dashboard.hero.humidity"),
            "—",
            t("dashboard.hero.humidity.note"),
        );
        let (wind_tile, detail_wind, detail_wind_note) = hero_detail_tile(
            "weather-windy-symbolic",
            t("dashboard.hero.wind"),
            "—",
            t("dashboard.hero.wind.gusts").replace("{}", "—").as_str(),
        );
        let (uv_tile, detail_uv, detail_uv_note) =
            hero_detail_tile("weather-clear-symbolic", t("dashboard.hero.uv"), "—", "—");
        let (pressure_tile, detail_pressure, _) = hero_detail_tile(
            "speedometer-symbolic",
            t("dashboard.hero.pressure"),
            "—",
            t("dashboard.hero.pressure.note"),
        );
        let (visibility_tile, detail_visibility, _) = hero_detail_tile(
            "weather-fog-symbolic",
            t("dashboard.hero.visibility"),
            "—",
            t("dashboard.hero.visibility.note"),
        );
        let (sun_tile, detail_sun, _) = hero_detail_tile(
            "weather-clear-symbolic",
            t("dashboard.hero.sun"),
            "—",
            t("dashboard.hero.sun.note"),
        );
        detail_sun.add_css_class("hero-detail-value-compact");

        for tile in [
            humidity_tile,
            wind_tile,
            uv_tile,
            pressure_tile,
            visibility_tile,
            sun_tile,
        ] {
            details.insert(&tile, -1);
        }
        hero.append(&details);
        content.append(&hero);

        // ---- Hourly and wind ----------------------------------------------
        let forecast_card = gtk::Box::new(gtk::Orientation::Vertical, 12);
        forecast_card.add_css_class("clima-card");

        let forecast_head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let forecast_titles = gtk::Box::new(gtk::Orientation::Vertical, 2);
        forecast_titles.set_hexpand(true);
        forecast_titles.append(&section_title(t("dashboard.hourly.title")));
        forecast_titles.append(&section_subtitle(t("dashboard.hourly.subtitle")));
        forecast_head.append(&forecast_titles);

        let forecast_stack = gtk::Stack::new();
        forecast_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        forecast_stack.set_transition_duration(160);
        forecast_stack.set_vhomogeneous(false);

        let hourly_switcher = gtk::StackSwitcher::new();
        hourly_switcher.set_valign(gtk::Align::Center);
        hourly_switcher.set_stack(Some(&forecast_stack));
        forecast_head.append(&hourly_switcher);
        forecast_card.append(&forecast_head);

        let hourly_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .build();
        hourly_scroll.set_margin_top(2);
        let hourly_box = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        hourly_scroll.set_child(Some(&hourly_box));
        forecast_stack.add_titled(&hourly_scroll, Some("hourly"), t("dashboard.hourly.tab"));

        let wind_box = gtk::FlowBox::new();
        wind_box.add_css_class("wind-grid");
        wind_box.set_selection_mode(gtk::SelectionMode::None);
        wind_box.set_homogeneous(true);
        wind_box.set_column_spacing(4);
        wind_box.set_row_spacing(4);
        wind_box.set_max_children_per_line(2);
        wind_box.set_min_children_per_line(1);
        wind_box.set_margin_top(2);
        forecast_stack.add_titled(&wind_box, Some("wind"), t("dashboard.wind.tab"));
        let wind_page = forecast_stack.page(&wind_box);
        wind_page.set_visible(false);
        hourly_switcher.set_visible(false);

        let wind_switcher = hourly_switcher.clone();
        forecast_card.append(&forecast_stack);
        content.append(&forecast_card);

        // ---- Chart --------------------------------------------------------
        let chart_card = gtk::Box::new(gtk::Orientation::Vertical, 10);
        chart_card.add_css_class("clima-card");

        let chart_head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let chart_titles = gtk::Box::new(gtk::Orientation::Vertical, 2);
        chart_titles.set_hexpand(true);
        chart_titles.append(&section_title(t("dashboard.chart.title")));
        chart_titles.append(&section_subtitle(t("dashboard.chart.subtitle")));
        chart_head.append(&chart_titles);

        let legend = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        legend.set_valign(gtk::Align::Center);
        legend.append(&legend_item(
            "legend-temp",
            t("dashboard.chart.legend.temp"),
        ));
        legend.append(&legend_item(
            "legend-rain",
            t("dashboard.chart.legend.rain"),
        ));
        chart_head.append(&legend);
        chart_card.append(&chart_head);

        let chart_data: Rc<RefCell<Option<WeatherForecast>>> = Rc::new(RefCell::new(None));
        let selected_hour: Rc<RefCell<usize>> = Rc::new(RefCell::new(0));
        let display: Rc<Cell<DisplayOptions>> = Rc::new(Cell::new(DisplayOptions::default()));

        let selected_label = gtk::Label::new(Some(""));
        selected_label.add_css_class("chart-caption");
        selected_label.set_xalign(0.0);
        selected_label.set_halign(gtk::Align::Start);

        let chart = gtk::DrawingArea::new();
        chart.set_content_height(190);
        chart.set_hexpand(true);
        chart.set_tooltip_text(Some(t("dashboard.chart.tooltip")));
        let chart_data_for_draw = Rc::clone(&chart_data);
        let selected_for_draw = Rc::clone(&selected_hour);
        let units_for_draw = Rc::clone(&display);
        chart.set_draw_func(move |area, cr, width, height| {
            let color = area.color();
            draw_chart(
                cr,
                width,
                height,
                chart_data_for_draw.borrow().as_ref(),
                *selected_for_draw.borrow(),
                (
                    color.red() as f64,
                    color.green() as f64,
                    color.blue() as f64,
                ),
                units_for_draw.get(),
            );
        });

        let gesture = gtk::GestureClick::new();
        let chart_data_for_click = Rc::clone(&chart_data);
        let selected_for_click = Rc::clone(&selected_hour);
        let units_for_click = Rc::clone(&display);
        let label_for_click = selected_label.clone();
        let chart_weak = chart.downgrade();
        gesture.connect_released(move |_, _n, x, _y| {
            let Some(chart) = chart_weak.upgrade() else {
                return;
            };
            let width = chart.width() as f64;
            if width <= 0.0 {
                return;
            }
            let data = chart_data_for_click.borrow();
            let Some(forecast) = data.as_ref() else {
                return;
            };
            let hours = visible_hours(forecast);
            let count = hours.len();
            if count == 0 {
                return;
            }
            let plot_width = (width - CHART_MARGIN_LEFT - CHART_MARGIN_RIGHT).max(1.0);
            let index = ((x - CHART_MARGIN_LEFT) / (plot_width / count as f64))
                .floor()
                .clamp(0.0, (count - 1) as f64) as usize;
            *selected_for_click.borrow_mut() = index;
            label_for_click.set_label(&hour_detail_text(&hours[index], units_for_click.get()));
            chart.queue_draw();
        });
        chart.add_controller(gesture);

        chart_card.append(&chart);
        chart_card.append(&selected_label);
        content.append(&chart_card);

        // ---- Daily --------------------------------------------------------
        let daily_card = section_card(t("dashboard.daily.title"), t("dashboard.daily.subtitle"));
        let daily_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        daily_card.append(&daily_box);
        content.append(&daily_card);

        // ---- Footer -------------------------------------------------------
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        footer.set_margin_top(4);
        let cache_dot = gtk::Label::new(Some("●"));
        cache_dot.add_css_class("status-dot");
        let cache_status = gtk::Label::new(Some(""));
        cache_status.add_css_class("status-text");
        cache_status.set_xalign(0.0);
        footer.append(&cache_dot);
        footer.append(&cache_status);
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        footer.append(&spacer);
        let attribution = gtk::Label::new(Some(t("dashboard.footer.attribution")));
        attribution.add_css_class("footer-note");
        footer.append(&attribution);
        content.append(&footer);

        let clamp = adw::Clamp::builder()
            .maximum_size(CONTENT_MAX_WIDTH)
            .tightening_threshold(680)
            .child(&content)
            .build();

        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .child(&clamp)
            .build();

        let style_manager = adw::StyleManager::default();
        let root_for_theme = root.clone();
        let root_for_apply = root_for_theme.clone();
        let apply_theme = move || {
            let style_manager = adw::StyleManager::default();
            if style_manager.is_dark() {
                root_for_apply.add_css_class("clima-dark");
            } else {
                root_for_apply.remove_css_class("clima-dark");
            }
        };
        apply_theme();
        let root_for_notify = root_for_theme.clone();
        style_manager.connect_dark_notify(move |_| {
            let style_manager = adw::StyleManager::default();
            if style_manager.is_dark() {
                root_for_notify.add_css_class("clima-dark");
            } else {
                root_for_notify.remove_css_class("clima-dark");
            }
        });

        Rc::new(Self {
            root,
            hero,
            hero_location,
            current_icon,
            current_temp,
            unit_label,
            current_condition,
            current_feels,
            current_range,
            cache_dot,
            cache_status,
            hourly_box,
            wind_box,
            forecast_stack,
            wind_page,
            wind_switcher,
            chart,
            chart_data,
            selected_hour,
            selected_label,
            display,
            daily_box,
            detail_humidity,
            detail_wind,
            detail_wind_note,
            detail_pressure,
            detail_uv,
            detail_uv_note,
            detail_visibility,
            detail_sun,
        })
    }

    pub fn widget(&self) -> &gtk::Widget {
        self.root.upcast_ref()
    }

    pub fn set_forecast(
        &self,
        forecast: &WeatherForecast,
        from_cache: bool,
        stale: bool,
        location_name: &str,
        display: DisplayOptions,
    ) {
        self.display.set(display);

        // ---- Hero ---------------------------------------------------------
        self.hero_location.set_label(location_name);
        for tone in HERO_TONES {
            self.hero.remove_css_class(tone);
        }
        self.hero
            .add_css_class(icons::hero_tone(forecast.current.weather_code));
        if forecast.current.is_day {
            self.hero.remove_css_class("night");
        } else {
            self.hero.add_css_class("night");
        }

        icons::apply_weather(
            &self.current_icon,
            forecast.current.weather_code,
            forecast.current.is_day,
            120,
        );
        self.unit_label.set_label(display.temperature_suffix());
        self.current_temp.set_label(&format!(
            "{:.0}",
            display.temperature(forecast.current.temperature)
        ));
        self.current_condition
            .set_label(forecast.current.condition());
        self.current_feels
            .set_label(&t("dashboard.hero.feels").replace(
                "{}",
                &display.temperature_text(forecast.current.apparent_temperature),
            ));
        if let (Some(max), Some(min)) = (
            forecast.daily.first().map(|day| day.temperature_max),
            forecast.daily.first().map(|day| day.temperature_min),
        ) {
            self.current_range.set_label(
                &t("dashboard.hero.range")
                    .replace("{}", &display.temperature_text(max))
                    .replace("{}", &display.temperature_text(min)),
            );
        }

        // ---- Hourly -------------------------------------------------------
        while let Some(child) = self.hourly_box.first_child() {
            self.hourly_box.remove(&child);
        }
        for (index, hour) in visible_hours(forecast).iter().enumerate() {
            self.hourly_box
                .append(&hourly_item(hour, index == 0, display));
        }

        // ---- Wind ---------------------------------------------------------
        while let Some(child) = self.wind_box.first_child() {
            self.wind_box.remove(&child);
        }
        let wind_hours: Vec<&HourlyForecast> = visible_hours(forecast)
            .iter()
            .filter(|hour| hour.wind_direction.is_some())
            .step_by(3)
            .collect();
        for hour in wind_hours {
            self.wind_box.append(&wind_item(hour, display));
        }
        let has_wind = !self.wind_box.first_child().is_none();
        self.wind_page.set_visible(has_wind);
        self.wind_switcher.set_visible(has_wind);
        if has_wind {
            self.forecast_stack.set_visible_child_name("hourly");
        }

        // ---- Daily --------------------------------------------------------
        while let Some(child) = self.daily_box.first_child() {
            self.daily_box.remove(&child);
        }
        let (global_min, global_max) = daily_range(forecast);
        let last_index = forecast.daily.len().saturating_sub(1);
        for (index, day) in forecast.daily.iter().enumerate() {
            self.daily_box
                .append(&daily_row(day, index, global_min, global_max, display));
            if index < last_index {
                let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
                separator.add_css_class("daily-separator");
                self.daily_box.append(&separator);
            }
        }

        // ---- Details ------------------------------------------------------
        let current_visibility = visible_hours(forecast)
            .first()
            .map(|hour| hour.visibility / 1000.0)
            .unwrap_or(0.0);
        self.detail_humidity
            .set_label(&format!("{:.0} %", forecast.current.relative_humidity));
        self.detail_wind
            .set_label(&display.units.wind_text(forecast.current.wind_speed));
        let wind_note = if let Some(direction) = forecast.current.wind_direction {
            format!(
                "{} · {}",
                cardinal(direction),
                t("dashboard.hero.wind.gusts")
                    .replace("{}", &display.units.wind_text(forecast.current.wind_gusts))
            )
        } else {
            t("dashboard.hero.wind.gusts")
                .replace("{}", &display.units.wind_text(forecast.current.wind_gusts))
        };
        self.detail_wind_note.set_label(&wind_note);
        let uv = forecast
            .daily
            .first()
            .map(|day| day.uv_index_max)
            .unwrap_or(0.0);
        self.detail_uv.set_label(&format!("{uv:.1}"));
        self.detail_uv_note.set_label(uv_category(uv));
        self.detail_pressure
            .set_label(&display.pressure_text(forecast.current.pressure_msl));
        self.detail_visibility
            .set_label(&display.units.visibility_text(current_visibility));
        if let Some(day) = forecast.daily.first() {
            self.detail_sun.set_label(&format!(
                "{} · {}",
                display.format_time(&day.sunrise),
                display.format_time(&day.sunset)
            ));
        }

        // ---- Chart --------------------------------------------------------
        *self.chart_data.borrow_mut() = Some(forecast.clone());
        *self.selected_hour.borrow_mut() = 0;
        if let Some(hour) = visible_hours(forecast).first() {
            self.selected_label
                .set_label(&hour_detail_text(hour, display));
        }
        self.chart.queue_draw();

        // ---- Cache status -------------------------------------------------
        for state in CACHE_STATES {
            self.cache_dot.remove_css_class(state);
            self.cache_status.remove_css_class(state);
        }
        let (state, text) = if stale {
            ("status-stale", t("dashboard.status.stale"))
        } else if from_cache {
            ("status-cached", t("dashboard.status.cached"))
        } else {
            ("status-fresh", t("dashboard.status.fresh"))
        };
        self.cache_dot.add_css_class(state);
        self.cache_status.add_css_class(state);
        self.cache_status.set_label(text);
    }
}

// -------------------------------------------------------------------------
// Widget builders
// -------------------------------------------------------------------------

fn hero_detail_tile(
    icon_name: &str,
    title: &str,
    value: &str,
    note: &str,
) -> (gtk::FlowBoxChild, gtk::Label, gtk::Label) {
    let tile = gtk::Box::new(gtk::Orientation::Vertical, 4);
    tile.add_css_class("hero-detail");
    tile.set_hexpand(true);

    let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    head.add_css_class("hero-detail-head");
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.set_pixel_size(14);
    let title_label = gtk::Label::new(Some(title));
    title_label.add_css_class("hero-detail-title");
    head.append(&icon);
    head.append(&title_label);
    tile.append(&head);

    let value_label = gtk::Label::new(Some(value));
    value_label.add_css_class("hero-detail-value");
    value_label.set_xalign(0.0);
    value_label.set_halign(gtk::Align::Start);
    value_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    tile.append(&value_label);

    let note_label = gtk::Label::new(Some(note));
    note_label.add_css_class("hero-detail-sub");
    note_label.set_xalign(0.0);
    note_label.set_halign(gtk::Align::Start);
    note_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    tile.append(&note_label);

    let child = gtk::FlowBoxChild::new();
    child.set_child(Some(&tile));
    child.set_hexpand(true);
    child.set_valign(gtk::Align::Fill);
    (child, value_label, note_label)
}

fn wind_item(hour: &HourlyForecast, display: DisplayOptions) -> gtk::Box {
    let item = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    item.add_css_class("wind-item");
    item.set_hexpand(true);
    item.set_margin_top(4);
    item.set_margin_bottom(4);

    let time = gtk::Label::new(Some(&display.format_time(&hour.time)));
    time.add_css_class("wind-time");
    time.set_size_request(56, -1);
    time.set_xalign(0.0);
    item.append(&time);

    let direction = hour.wind_direction.unwrap_or(0.0);
    let arrow = wind_direction_icon(direction, 34);
    item.append(&arrow);

    let speed = gtk::Label::new(Some(&display.units.wind_text(hour.wind_speed)));
    speed.add_css_class("wind-speed");
    speed.set_hexpand(true);
    speed.set_xalign(0.0);
    item.append(&speed);

    let cardinal_label = gtk::Label::new(Some(cardinal(direction)));
    cardinal_label.add_css_class("wind-cardinal");
    cardinal_label.set_size_request(34, -1);
    cardinal_label.set_xalign(1.0);
    item.append(&cardinal_label);

    item.set_tooltip_text(Some(&format!(
        "{} {} · {}",
        t("dashboard.hero.wind"),
        cardinal(direction),
        t("dashboard.hero.wind.gusts").replace("{}", &display.units.wind_text(hour.wind_gusts))
    )));

    item
}

fn cardinal(bearing: f64) -> &'static str {
    let points = [
        t("cardinal.n"),
        t("cardinal.ne"),
        t("cardinal.e"),
        t("cardinal.se"),
        t("cardinal.s"),
        t("cardinal.sw"),
        t("cardinal.w"),
        t("cardinal.nw"),
    ];
    let normalized = bearing.rem_euclid(360.0);
    let index = (((normalized + 22.5) / 45.0).floor() as usize) % 8;
    points[index]
}

fn wind_direction_icon(bearing: f64, size: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.add_css_class("wind-arrow");
    area.set_content_width(size);
    area.set_content_height(size);
    area.set_size_request(size, size);
    area.set_halign(gtk::Align::Center);
    area.set_valign(gtk::Align::Center);

    let angle = bearing.to_radians();
    area.set_draw_func(move |widget, cr, width, height| {
        let color = widget.color();
        let (r, g, b) = (
            color.red() as f64,
            color.green() as f64,
            color.blue() as f64,
        );
        let cx = width as f64 / 2.0;
        let cy = height as f64 / 2.0;
        let radius = (size as f64 / 2.0) - 2.0;

        // Soft chip background.
        cr.set_source_rgba(r, g, b, 0.08);
        cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
        cr.fill().ok();
        cr.set_source_rgba(r, g, b, 0.16);
        cr.set_line_width(1.0);
        cr.arc(cx, cy, radius, 0.0, std::f64::consts::TAU);
        cr.stroke().ok();

        // Arrow pointing toward the origin of the wind.
        let _ = cr.save();
        cr.translate(cx, cy);
        cr.rotate(angle);
        cr.set_source_rgba(r, g, b, 0.88);
        cr.set_line_width(2.0);
        cr.set_line_cap(gtk::cairo::LineCap::Round);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        let length = radius * 0.62;
        cr.move_to(0.0, length * 0.5);
        cr.line_to(0.0, -length);
        cr.move_to(-length * 0.34, -length + length * 0.34);
        cr.line_to(0.0, -length);
        cr.line_to(length * 0.34, -length + length * 0.34);
        cr.stroke().ok();
        let _ = cr.restore();
    });

    area
}

fn section_card(title: &str, subtitle: &str) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    card.add_css_class("clima-card");
    card.append(&section_title(title));
    card.append(&section_subtitle(subtitle));
    card
}

fn section_title(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("section-title");
    label.set_xalign(0.0);
    label.set_halign(gtk::Align::Start);
    label
}

fn section_subtitle(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("section-subtitle");
    label.set_xalign(0.0);
    label.set_halign(gtk::Align::Start);
    label
}

fn legend_item(class: &str, text: &str) -> gtk::Box {
    let item = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    let dot = gtk::Label::new(Some("●"));
    dot.add_css_class("legend-dot");
    dot.add_css_class(class);
    let label = gtk::Label::new(Some(text));
    label.add_css_class("legend-label");
    item.append(&dot);
    item.append(&label);
    item
}

/// Weather artwork sits on a soft circular chip so the white clouds remain
/// legible on light backgrounds without losing the colorful Meteocons style.
fn weather_icon_chip(code: WeatherCode, is_day: bool, size: i32) -> gtk::Box {
    let chip = gtk::Box::new(gtk::Orientation::Vertical, 0);
    chip.add_css_class("weather-icon-chip");
    chip.set_size_request(size + 8, size + 8);
    chip.set_halign(gtk::Align::Center);
    chip.set_valign(gtk::Align::Center);

    let icon = icons::weather_image(code, is_day, size);
    icon.set_halign(gtk::Align::Center);
    icon.set_valign(gtk::Align::Center);
    chip.append(&icon);
    chip
}

fn hourly_item(hour: &HourlyForecast, is_now: bool, display: DisplayOptions) -> gtk::Box {
    let item = gtk::Box::new(gtk::Orientation::Vertical, 6);
    item.add_css_class("hourly-item");
    if is_now {
        item.add_css_class("hourly-now");
    }
    item.set_size_request(70, -1);
    item.set_tooltip_text(Some(&format!(
        "{} · {}",
        display.format_time(&hour.time),
        hour.condition()
    )));

    let time_label = gtk::Label::new(Some(&if is_now {
        t("dashboard.now").to_string()
    } else {
        display.format_time(&hour.time)
    }));
    time_label.add_css_class("hourly-time");
    item.append(&time_label);

    let icon = weather_icon_chip(hour.weather_code, hour.is_day, 34);
    icon.set_margin_top(2);
    icon.set_margin_bottom(2);
    item.append(&icon);

    let temp = gtk::Label::new(Some(&display.temperature_text(hour.temperature)));
    temp.add_css_class("hourly-temp");
    item.append(&temp);

    let probability = gtk::Label::new(Some(&format!("{:.0} %", hour.precipitation_probability)));
    probability.add_css_class("hourly-precip");
    item.append(&probability);

    let wind = gtk::Label::new(Some(&display.units.wind_text(hour.wind_speed)));
    wind.add_css_class("hourly-wind");
    item.append(&wind);

    item
}

fn daily_row(
    day: &DailyForecast,
    index: usize,
    global_min: f64,
    global_max: f64,
    display: DisplayOptions,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.add_css_class("daily-row");

    let min_value = display.temperature(day.temperature_min);
    let max_value = display.temperature(day.temperature_max);
    let global_min = display.temperature(global_min);
    let global_max = display.temperature(global_max);

    let name = gtk::Label::new(Some(&day_name(index, &day.date)));
    name.add_css_class("daily-day");
    name.set_size_request(58, -1);
    name.set_xalign(0.0);
    row.append(&name);

    let icon = weather_icon_chip(day.weather_code, true, 34);
    row.append(&icon);

    let condition = gtk::Label::new(Some(day.condition()));
    condition.add_css_class("daily-condition");
    condition.set_xalign(0.0);
    condition.set_hexpand(true);
    condition.set_ellipsize(gtk::pango::EllipsizeMode::End);
    condition.set_max_width_chars(16);
    row.append(&condition);

    let precipitation = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    precipitation.set_valign(gtk::Align::Center);
    let drop = icons::symbol_image("raindrop", 13, "weather-showers-symbolic");
    let probability = gtk::Label::new(Some(&format!("{:.0} %", day.precipitation_probability_max)));
    probability.add_css_class("daily-precip");
    precipitation.append(&drop);
    precipitation.append(&probability);
    row.append(&precipitation);

    let temp_width = if display.temperature_suffix() == "K" {
        48
    } else {
        34
    };
    let min = gtk::Label::new(Some(&display.temperature_text(day.temperature_min)));
    min.add_css_class("daily-temp-min");
    min.set_size_request(temp_width, -1);
    min.set_xalign(1.0);
    row.append(&min);

    row.append(&range_bar(min_value, max_value, global_min, global_max));

    let max = gtk::Label::new(Some(&display.temperature_text(day.temperature_max)));
    max.add_css_class("daily-temp-max");
    max.set_size_request(temp_width, -1);
    max.set_xalign(1.0);
    row.append(&max);

    row
}

fn range_bar(min: f64, max: f64, global_min: f64, global_max: f64) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(88);
    area.set_content_height(8);
    area.set_valign(gtk::Align::Center);
    area.set_tooltip_text(Some(
        &t("dashboard.daily.range")
            .replace("{}", &format!("{min:.0}"))
            .replace("{}", &format!("{max:.0}")),
    ));
    area.set_draw_func(move |area, cr, width, height| {
        let color = area.color();
        draw_range_bar(
            cr,
            width as f64,
            height as f64,
            min,
            max,
            (global_min, global_max),
            (
                color.red() as f64,
                color.green() as f64,
                color.blue() as f64,
            ),
        );
    });
    area
}

// -------------------------------------------------------------------------
// Data helpers
// -------------------------------------------------------------------------

/// Index of the hourly entry that matches the current local hour.
fn current_hour_index(forecast: &WeatherForecast) -> usize {
    let Some(prefix) = forecast.current.time.get(0..13) else {
        return 0;
    };
    forecast
        .hourly
        .iter()
        .position(|hour| hour.time.get(0..13) == Some(prefix))
        .unwrap_or(0)
}

/// Hourly slice starting at the current local hour.
fn visible_hours(forecast: &WeatherForecast) -> &[HourlyForecast] {
    let start = current_hour_index(forecast);
    let end = (start + VISIBLE_HOURS).min(forecast.hourly.len());
    forecast.hourly.get(start..end).unwrap_or(&[])
}

fn daily_range(forecast: &WeatherForecast) -> (f64, f64) {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for day in &forecast.daily {
        min = min.min(day.temperature_min);
        max = max.max(day.temperature_max);
    }
    if !min.is_finite() || !max.is_finite() {
        return (0.0, 1.0);
    }
    if (max - min).abs() < 1.0 {
        return (min - 1.0, max + 1.0);
    }
    (min, max)
}

fn hour_detail_text(hour: &HourlyForecast, display: DisplayOptions) -> String {
    format!(
        "{} · {} · {:.0} % · {} · {}",
        display.format_time(&hour.time),
        display.temperature_text(hour.temperature),
        hour.precipitation_probability,
        display.units.precipitation_text(hour.precipitation),
        display.units.wind_text(hour.wind_speed)
    )
}

fn day_name(index: usize, date: &str) -> String {
    match index {
        0 => t("weekday.today").to_string(),
        1 => t("weekday.tomorrow").to_string(),
        _ => weekday_short(date)
            .map(str::to_string)
            .unwrap_or_else(|| date.to_string()),
    }
}

fn weekday_short(date: &str) -> Option<&'static str> {
    let mut parts = date.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    // Sakamoto's algorithm. 0 is Sunday.
    const OFFSETS: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let year = if month < 3 { year - 1 } else { year };
    let index =
        (year + year / 4 - year / 100 + year / 400 + OFFSETS[(month - 1) as usize] + day as i32)
            .rem_euclid(7) as usize;
    let names = [
        t("weekday.short.0"),
        t("weekday.short.1"),
        t("weekday.short.2"),
        t("weekday.short.3"),
        t("weekday.short.4"),
        t("weekday.short.5"),
        t("weekday.short.6"),
    ];
    Some(names[index])
}

fn uv_category(uv: f64) -> &'static str {
    if uv < 3.0 {
        t("uv.low")
    } else if uv < 6.0 {
        t("uv.moderate")
    } else if uv < 8.0 {
        t("uv.high")
    } else if uv < 11.0 {
        t("uv.very_high")
    } else {
        t("uv.extreme")
    }
}

// -------------------------------------------------------------------------
// Cairo drawing
// -------------------------------------------------------------------------

fn draw_chart(
    cr: &gtk::cairo::Context,
    width: i32,
    height: i32,
    forecast: Option<&WeatherForecast>,
    selected: usize,
    foreground: (f64, f64, f64),
    display: DisplayOptions,
) {
    let width = width as f64;
    let height = height as f64;
    if width <= CHART_MARGIN_LEFT + CHART_MARGIN_RIGHT || height <= 40.0 {
        return;
    }

    let (fg_r, fg_g, fg_b) = foreground;
    let margin_top = 12.0;
    let margin_bottom = 22.0;
    let plot_w = width - CHART_MARGIN_LEFT - CHART_MARGIN_RIGHT;
    let plot_h = height - margin_top - margin_bottom;

    let Some(forecast) = forecast else {
        return;
    };
    let hourly = visible_hours(forecast);
    let count = hourly.len();
    if count == 0 {
        return;
    }

    // Horizontal grid.
    cr.set_line_width(1.0);
    for step in 0..=3 {
        let y = margin_top + plot_h * step as f64 / 3.0;
        cr.set_source_rgba(fg_r, fg_g, fg_b, 0.08);
        cr.move_to(CHART_MARGIN_LEFT, y);
        cr.line_to(CHART_MARGIN_LEFT + plot_w, y);
        cr.stroke().ok();
    }

    let mut t_min_c = f64::INFINITY;
    let mut t_max_c = f64::NEG_INFINITY;
    let mut p_max_mm = 0.0_f64;
    for hour in hourly {
        t_min_c = t_min_c.min(hour.temperature);
        t_max_c = t_max_c.max(hour.temperature);
        p_max_mm = p_max_mm.max(hour.precipitation);
    }
    if !t_min_c.is_finite() {
        t_min_c = 0.0;
    }
    if !t_max_c.is_finite() {
        t_max_c = 1.0;
    }
    if (t_max_c - t_min_c).abs() < 0.5 {
        t_max_c += 1.0;
        t_min_c -= 1.0;
    }
    let t_min = display.temperature(t_min_c);
    let t_max = display.temperature(t_max_c);
    let mut p_max = display.units.precipitation(p_max_mm);
    if p_max < display.units.precipitation(0.1) {
        p_max = display.units.precipitation(1.0);
    }

    let slot = plot_w / count as f64;
    let bar_width = (slot * 0.34).clamp(3.0, 13.0);

    // Precipitation bars, drawn behind the temperature curve.
    for (index, hour) in hourly.iter().enumerate() {
        if hour.precipitation <= 0.0 {
            continue;
        }
        let x = CHART_MARGIN_LEFT + (index as f64 + 0.5) * slot;
        let precipitation = display.units.precipitation(hour.precipitation);
        let bar_height = ((precipitation / p_max) * plot_h * 0.82).max(2.0);
        let top = margin_top + plot_h - bar_height;
        let gradient = gtk::cairo::LinearGradient::new(0.0, top, 0.0, margin_top + plot_h);
        gradient.add_color_stop_rgba(0.0, 0.30, 0.63, 1.0, 0.72);
        gradient.add_color_stop_rgba(1.0, 0.27, 0.49, 0.92, 0.28);
        cr.set_source(&gradient).ok();
        rounded_rect(
            cr,
            x - bar_width / 2.0,
            top,
            bar_width,
            bar_height,
            bar_width / 2.0,
        );
        cr.fill().ok();
    }

    let point = |index: usize, hour: &HourlyForecast| {
        let x = CHART_MARGIN_LEFT + (index as f64 + 0.5) * slot;
        let temperature = display.temperature(hour.temperature);
        let y = margin_top + plot_h - ((temperature - t_min) / (t_max - t_min)) * plot_h;
        (x, y)
    };

    // Soft area under the temperature line.
    let (first_x, _) = point(0, &hourly[0]);
    let (last_x, _) = point(count - 1, &hourly[count - 1]);
    cr.move_to(first_x, margin_top + plot_h);
    for (index, hour) in hourly.iter().enumerate() {
        let (x, y) = point(index, hour);
        cr.line_to(x, y);
    }
    cr.line_to(last_x, margin_top + plot_h);
    cr.close_path();
    let fill = gtk::cairo::LinearGradient::new(0.0, margin_top, 0.0, margin_top + plot_h);
    fill.add_color_stop_rgba(0.0, 1.0, 0.64, 0.20, 0.26);
    fill.add_color_stop_rgba(1.0, 1.0, 0.64, 0.20, 0.02);
    cr.set_source(&fill).ok();
    cr.fill().ok();

    // Temperature line.
    cr.set_source_rgb(1.0, 0.62, 0.18);
    cr.set_line_width(2.6);
    cr.set_line_join(gtk::cairo::LineJoin::Round);
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    for (index, hour) in hourly.iter().enumerate() {
        let (x, y) = point(index, hour);
        if index == 0 {
            cr.move_to(x, y);
        } else {
            cr.line_to(x, y);
        }
    }
    cr.stroke().ok();

    // Selected hour marker.
    if selected < count {
        let (x, _) = point(selected, &hourly[selected]);
        cr.set_source_rgba(fg_r, fg_g, fg_b, 0.22);
        cr.set_line_width(1.0);
        cr.move_to(x, margin_top);
        cr.line_to(x, margin_top + plot_h);
        cr.stroke().ok();
    }

    for (index, hour) in hourly.iter().enumerate() {
        let (x, y) = point(index, hour);
        let selected_point = index == selected;
        cr.set_source_rgb(1.0, 0.62, 0.18);
        cr.arc(
            x,
            y,
            if selected_point { 4.4 } else { 2.6 },
            0.0,
            std::f64::consts::TAU,
        );
        cr.fill().ok();
        if selected_point {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.92);
            cr.arc(x, y, 1.8, 0.0, std::f64::consts::TAU);
            cr.fill().ok();
        }
    }

    // Axis labels.
    cr.set_font_size(10.0);
    cr.set_source_rgba(fg_r, fg_g, fg_b, 0.55);
    draw_text_right(
        cr,
        &display.temperature_axis_text(t_max_c),
        CHART_MARGIN_LEFT - 7.0,
        margin_top + 4.0,
    );
    draw_text_right(
        cr,
        &display.temperature_axis_text(t_min_c),
        CHART_MARGIN_LEFT - 7.0,
        margin_top + plot_h,
    );
    draw_text_right(
        cr,
        &display.units.precipitation_text(p_max_mm),
        width - 4.0,
        margin_top + 4.0,
    );

    for index in (0..count).step_by(4) {
        let (x, _) = point(index, &hourly[index]);
        let text = display.format_time(&hourly[index].time);
        if let Ok(extents) = cr.text_extents(&text) {
            cr.move_to(x - extents.width() / 2.0, height - 6.0);
            cr.show_text(&text).ok();
        }
    }
}

fn draw_range_bar(
    cr: &gtk::cairo::Context,
    width: f64,
    height: f64,
    min: f64,
    max: f64,
    global: (f64, f64),
    foreground: (f64, f64, f64),
) {
    let (global_min, global_max) = global;
    let (fg_r, fg_g, fg_b) = foreground;
    let span = (global_max - global_min).max(0.1);
    let start = ((min - global_min) / span).clamp(0.0, 1.0) * width;
    let end = ((max - global_min) / span).clamp(0.0, 1.0) * width;
    let (start, end) = if end - start < 6.0 {
        let center = (start + end) / 2.0;
        ((center - 3.0).max(0.0), (center + 3.0).min(width))
    } else {
        (start, end)
    };

    cr.set_source_rgba(fg_r, fg_g, fg_b, 0.12);
    rounded_rect(cr, 0.0, 0.0, width, height, height / 2.0);
    cr.fill().ok();

    let gradient = gtk::cairo::LinearGradient::new(start, 0.0, end, 0.0);
    gradient.add_color_stop_rgb(0.0, 0.29, 0.66, 1.0);
    gradient.add_color_stop_rgb(0.55, 1.0, 0.78, 0.30);
    gradient.add_color_stop_rgb(1.0, 1.0, 0.55, 0.20);
    cr.set_source(&gradient).ok();
    rounded_rect(cr, start, 0.0, end - start, height, height / 2.0);
    cr.fill().ok();
}

fn rounded_rect(cr: &gtk::cairo::Context, x: f64, y: f64, width: f64, height: f64, radius: f64) {
    let radius = radius.min(width / 2.0).min(height / 2.0);
    cr.new_sub_path();
    cr.arc(
        x + width - radius,
        y + radius,
        radius,
        -std::f64::consts::FRAC_PI_2,
        0.0,
    );
    cr.arc(
        x + width - radius,
        y + height - radius,
        radius,
        0.0,
        std::f64::consts::FRAC_PI_2,
    );
    cr.arc(
        x + radius,
        y + height - radius,
        radius,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cr.arc(
        x + radius,
        y + radius,
        radius,
        std::f64::consts::PI,
        3.0 * std::f64::consts::FRAC_PI_2,
    );
    cr.close_path();
}

fn draw_text_right(cr: &gtk::cairo::Context, text: &str, right: f64, baseline: f64) {
    if let Ok(extents) = cr.text_extents(text) {
        cr.move_to(right - extents.width(), baseline);
        cr.show_text(text).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_match_known_dates() {
        assert_eq!(weekday_short("2026-11-12"), Some(t("weekday.short.4")));
        assert_eq!(weekday_short("2026-11-14"), Some(t("weekday.short.6")));
        assert_eq!(weekday_short("2024-02-29"), Some(t("weekday.short.4")));
        assert_eq!(weekday_short("not-a-date"), None);
    }

    #[test]
    fn day_names_are_localized() {
        assert_eq!(day_name(0, "2026-11-12"), t("weekday.today"));
        assert_eq!(day_name(1, "2026-11-13"), t("weekday.tomorrow"));
        assert_eq!(day_name(2, "2026-11-14"), t("weekday.short.6"));
    }

    #[test]
    fn cardinals_cover_every_direction() {
        assert_eq!(cardinal(0.0), t("cardinal.n"));
        assert_eq!(cardinal(45.0), t("cardinal.ne"));
        assert_eq!(cardinal(90.0), t("cardinal.e"));
        assert_eq!(cardinal(135.0), t("cardinal.se"));
        assert_eq!(cardinal(180.0), t("cardinal.s"));
        assert_eq!(cardinal(225.0), t("cardinal.sw"));
        assert_eq!(cardinal(270.0), t("cardinal.w"));
        assert_eq!(cardinal(315.0), t("cardinal.nw"));
        assert_eq!(cardinal(360.0), t("cardinal.n"));
        assert_eq!(cardinal(-90.0), t("cardinal.w"));
    }

    #[test]
    fn uv_categories_follow_the_language() {
        crate::i18n::set_language(crate::i18n::Language::English);
        assert_eq!(uv_category(0.0), "Low");
        assert_eq!(uv_category(4.0), "Moderate");
        assert_eq!(uv_category(7.0), "High");
        assert_eq!(uv_category(9.0), "Very high");
        assert_eq!(uv_category(12.0), "Extreme");
        crate::i18n::set_language(crate::i18n::Language::Spanish);
    }
}
