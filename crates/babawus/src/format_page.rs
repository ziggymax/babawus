//! The format view: for the stick selected on the start screen, choose a label and a file
//! system, confirm, then wait while it is formatted, and see how it went. See "Format USB media"
//! in Requirements.md and issues 78-81 and 183. What to show comes from [`babawus_core::format_screen`]; this module only puts it on
//! the screen. The window keeps what the user has chosen in the widgets themselves.

use babawus_core::format_screen::{DriveChoice, ResultShown, ext4_allowed, ext4_note};
use babawus_core::language::Language;
use babawus_core::start_screen::Mark;
use babawus_core::text::Text;
use babawus_core::verdict_screen::VerdictMark;
use babawus_core::versions::Format;
use gtk4::prelude::*;
use gtk4::{
    Align, Box, Button, CheckButton, Entry, Image, Label, Orientation, PolicyType, ScrolledWindow,
    Separator, Spinner, Stack,
};

use crate::icons;
use crate::widget_id;

const MARGIN: i32 = 32;
/// Above the heading. Less than at the sides, so that the page fits the window at its opening
/// size with every line showing (issue 183).
const MARGIN_TOP: i32 = 16;
const SPACING: i32 = 12;

/// Which part of the format view is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Choose,
    Working,
    Result,
}

pub struct FormatPage {
    pub root: Box,
    parts: Stack,
    title: Label,

    // Choosing.
    intro: Label,
    /// The stick that will be formatted, highlighted: its name, and what is on it now.
    target: Box,
    target_name: Label,
    target_contents: Label,
    /// Shown instead when the stick has gone, or may no longer be formatted.
    no_drives: Label,
    label_heading: Label,
    pub label: Entry,
    label_problem: Label,
    file_system_heading: Label,
    pub exfat: CheckButton,
    exfat_detail: Label,
    pub ext4: CheckButton,
    ext4_detail: Label,
    /// Why Ext4 can't be chosen, or that it asks for a password.
    ext4_note: Label,
    /// Whether this account is an administrator, who may choose Ext4 (issue 108).
    administrator: bool,
    warning: Label,
    warning_row: Box,
    pub understood: CheckButton,
    pub erase: Button,

    // Formatting.
    working: Label,
    working_detail: Label,

    // Done or failed.
    result_mark: Image,
    result_title: Label,
    result_detail: Label,
    result_message: Label,
    pub add: Button,
    pub try_again: Button,

    pub back: Button,
}

fn label(class: Option<&str>) -> Label {
    let label = Label::builder().xalign(0.0).wrap(true).build();
    if let Some(class) = class {
        label.add_css_class(class);
    }
    label
}

fn column() -> Box {
    Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(SPACING)
        .build()
}

/// A choice with a line in plain words below it.
fn choice(button: &CheckButton, detail: &Label) -> Box {
    detail.add_css_class("dim-label");
    detail.set_margin_start(28);
    let choice = Box::new(Orientation::Vertical, 2);
    choice.append(button);
    choice.append(detail);
    choice
}

impl FormatPage {
    /// `administrator` says whether this account may choose Ext4.
    pub fn new(administrator: bool) -> Self {
        let title = label(Some("babawus-title"));

        let intro = label(None);
        let target_name = label(Some("babawus-next-step"));
        let target_contents = label(None);
        let target_text = Box::new(Orientation::Vertical, 2);
        target_text.set_hexpand(true);
        target_text.append(&target_name);
        target_text.append(&target_contents);
        let target = Box::new(Orientation::Horizontal, SPACING);
        target.add_css_class("babawus-format-target");
        target.append(&icons::image(&icons::stick(false), 32));
        target.append(&target_text);
        let no_drives = label(Some("babawus-status"));
        let label_heading = label(Some("babawus-next-step"));
        let label_entry = Entry::builder()
            .max_length(babawus_core::format::MAX_LABEL as i32)
            .width_chars(14)
            .halign(Align::Start)
            .build();
        let label_problem = label(Some("dim-label"));
        let file_system_heading = label(Some("babawus-next-step"));
        let exfat = CheckButton::new();
        let ext4 = CheckButton::new();
        ext4.set_group(Some(&exfat));
        exfat.set_active(true);
        let exfat_detail = label(None);
        let ext4_detail = label(None);
        let ext4_note = label(None);
        ext4_note.set_margin_start(28);
        ext4_note.set_visible(false);
        ext4.set_sensitive(ext4_allowed(administrator));
        let warning = label(Some("babawus-next-step"));
        warning.set_hexpand(true);
        let warning_mark = icons::image(&icons::mark(Mark::Attention), 24);
        warning_mark.set_valign(Align::Start);
        let warning_row = Box::new(Orientation::Horizontal, SPACING);
        warning_row.append(&warning_mark);
        warning_row.append(&warning);
        let understood = CheckButton::new();
        let choose = column();
        choose.append(&intro);
        choose.append(&target);
        choose.append(&no_drives);
        // The field is beside its heading, not below it, to save the page a line (issue 183).
        let label_row = Box::new(Orientation::Horizontal, SPACING);
        label_row.append(&label_heading);
        label_row.append(&label_entry);
        choose.append(&label_row);
        choose.append(&label_problem);
        choose.append(&file_system_heading);
        choose.append(&choice(&exfat, &exfat_detail));
        let ext4_choice = choice(&ext4, &ext4_detail);
        ext4_choice.append(&ext4_note);
        choose.append(&ext4_choice);
        choose.append(&warning_row);
        choose.append(&understood);

        let spinner = Spinner::builder().spinning(true).build();
        let working = label(Some("babawus-status"));
        let working_row = Box::new(Orientation::Horizontal, 8);
        working_row.append(&spinner);
        working_row.append(&working);
        let working_detail = label(Some("babawus-next-step"));
        let working_part = column();
        working_part.append(&working_row);
        working_part.append(&working_detail);

        let result_mark = icons::image(&icons::verdict_mark(VerdictMark::Good), 32);
        let result_title = label(Some("babawus-verdict"));
        let result_row = Box::new(Orientation::Horizontal, SPACING);
        result_row.append(&result_mark);
        result_row.append(&result_title);
        let result_detail = label(Some("babawus-status"));
        let result_message = label(Some("dim-label"));
        result_message.set_selectable(true);
        let result_part = column();
        result_part.append(&result_row);
        result_part.append(&result_detail);
        result_part.append(&result_message);

        let parts = Stack::new();
        parts.add_named(&choose, Some("choose"));
        parts.add_named(&working_part, Some("working"));
        parts.add_named(&result_part, Some("result"));

        let page = column();
        page.set_margin_top(MARGIN_TOP);
        page.set_margin_bottom(SPACING);
        page.set_margin_start(MARGIN);
        page.set_margin_end(MARGIN);
        page.append(&title);
        page.append(&parts);
        let scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vexpand(true)
            .child(&page)
            .build();

        let erase = Button::new();
        erase.add_css_class("destructive-action");
        let add = Button::new();
        add.add_css_class("suggested-action");
        let try_again = Button::new();
        let back = Button::new();
        let buttons = Box::new(Orientation::Horizontal, 8);
        buttons.append(&erase);
        buttons.append(&add);
        buttons.append(&try_again);
        buttons.append(&back);
        widget_id::set(&title, "format-title");
        widget_id::set(&intro, "format-intro");
        widget_id::set(&target_name, "format-target-name");
        widget_id::set(&target_contents, "format-target-contents");
        widget_id::set(&no_drives, "format-no-drives");
        widget_id::set(&label_entry, "format-label");
        widget_id::set(&label_problem, "format-label-problem");
        widget_id::set(&exfat, "format-exfat");
        widget_id::set(&ext4, "format-ext4");
        widget_id::set(&ext4_note, "format-ext4-note");
        widget_id::set(&warning, "format-warning");
        widget_id::set(&understood, "format-understood");
        widget_id::set(&spinner, "format-spinner");
        widget_id::set(&working, "format-working");
        widget_id::set(&working_detail, "format-working-detail");
        widget_id::set(&result_mark, "format-result-mark");
        widget_id::set(&result_title, "format-result-title");
        widget_id::set(&result_detail, "format-result-detail");
        widget_id::set(&result_message, "format-result-message");
        widget_id::set(&erase, "format-erase");
        widget_id::set(&add, "format-add");
        widget_id::set(&try_again, "format-try-again");
        widget_id::set(&back, "format-back");
        // The buttons stay in view while the rest scrolls.
        let bottom = column();
        bottom.set_margin_bottom(MARGIN);
        bottom.set_margin_start(MARGIN);
        bottom.set_margin_end(MARGIN);
        bottom.append(&Separator::new(Orientation::Horizontal));
        bottom.append(&buttons);
        let root = Box::new(Orientation::Vertical, 0);
        root.append(&scroll);
        root.append(&bottom);

        Self {
            root,
            parts,
            title,
            intro,
            target,
            target_name,
            target_contents,
            no_drives,
            label_heading,
            label: label_entry,
            label_problem,
            file_system_heading,
            exfat,
            exfat_detail,
            ext4,
            ext4_detail,
            ext4_note,
            administrator,
            warning,
            warning_row,
            understood,
            erase,
            working,
            working_detail,
            result_mark,
            result_title,
            result_detail,
            result_message,
            add,
            try_again,
            back,
        }
    }

    /// Sets the texts that don't depend on what is chosen.
    pub fn set_texts(&self, language: Language) {
        self.title.set_label(Text::FormatHeading.get(language));
        self.intro.set_label(Text::FormatIntro.get(language));
        self.no_drives.set_label(Text::FormatNoDrives.get(language));
        self.label_heading
            .set_label(Text::FormatLabel.get(language));
        self.file_system_heading
            .set_label(Text::FormatFileSystem.get(language));
        self.exfat.set_label(Some(Text::FormatExFat.get(language)));
        self.exfat_detail
            .set_label(Text::FormatExFatDetail.get(language));
        self.ext4.set_label(Some(Text::FormatExt4.get(language)));
        self.ext4_detail
            .set_label(Text::FormatExt4Detail.get(language));
        self.understood
            .set_label(Some(Text::FormatUnderstood.get(language)));
        self.erase.set_label(Text::FormatErase.get(language));
        self.erase
            .set_tooltip_text(Some(Text::FormatEraseTooltip.get(language)));
        self.working_detail
            .set_label(Text::FormatWorkingDetail.get(language));
        self.add.set_label(Text::AddComputer.get(language));
        self.add
            .set_tooltip_text(Some(Text::AddComputerTooltip.get(language)));
        self.try_again.set_label(Text::TryAgain.get(language));
        self.try_again
            .set_tooltip_text(Some(Text::TryAgainTooltip.get(language)));
        self.back.set_label(Text::Back.get(language));
        self.back
            .set_tooltip_text(Some(Text::BackTooltip.get(language)));
    }

    /// Shows the stick that will be formatted, or that there is none any more.
    pub fn set_target(&self, choice: Option<&DriveChoice>) {
        if let Some(choice) = choice {
            self.target_name.set_label(&choice.name);
            self.target_contents.set_label(&choice.contents);
        }
        self.intro.set_visible(choice.is_some());
        self.target.set_visible(choice.is_some());
        self.no_drives.set_visible(choice.is_none());
    }

    pub fn format(&self) -> Format {
        if self.ext4.is_active() {
            Format::Ext4
        } else {
            Format::ExFat
        }
    }

    /// Shows the line under the Ext4 choice that goes with this account and what is chosen.
    pub fn show_ext4_note(&self, language: Language) {
        let note = ext4_note(self.administrator, self.ext4.is_active(), language);
        set_optional(&self.ext4_note, note);
    }

    /// Shows what goes with the current choice: the problem with the label, the warning, and
    /// whether "Erase and format" can be pressed.
    pub fn show_choice(
        &self,
        label_problem: Option<&str>,
        warning: Option<&str>,
        can_format: bool,
    ) {
        self.show(Part::Choose);
        set_optional(&self.label_problem, label_problem);
        self.warning.set_label(warning.unwrap_or_default());
        self.warning_row.set_visible(warning.is_some());
        self.understood.set_visible(warning.is_some());
        self.erase.set_sensitive(can_format);
    }

    pub fn show_working(&self, medium: &str, language: Language) {
        self.show(Part::Working);
        self.working
            .set_label(&Text::FormatWorking.fill(language, &[("label", medium)]));
    }

    pub fn show_result(&self, shown: &ResultShown) {
        self.show(Part::Result);
        let mark = if shown.succeeded {
            VerdictMark::Good
        } else {
            VerdictMark::Failed
        };
        self.result_mark
            .set_paintable(Some(&icons::verdict_mark(mark)));
        self.result_title.set_label(&shown.title);
        self.result_detail.set_label(&shown.detail);
        set_optional(&self.result_message, shown.message.as_deref());
        self.add.set_visible(shown.succeeded);
        self.try_again.set_visible(!shown.succeeded);
    }

    fn show(&self, part: Part) {
        let name = match part {
            Part::Choose => "choose",
            Part::Working => "working",
            Part::Result => "result",
        };
        // Only a change of part starts at the top: this runs on every keystroke too.
        if self.parts.visible_child_name().as_deref() != Some(name) {
            crate::scroll::to_top(&self.root);
            self.parts.set_visible_child_name(name);
        }
        self.erase.set_visible(part == Part::Choose);
        self.add.set_visible(false);
        self.try_again.set_visible(false);
        // Formatting can't be stopped, so there is no way back while it runs.
        self.back.set_visible(part != Part::Working);
    }
}

fn set_optional(label: &Label, text: Option<&str>) {
    label.set_label(text.unwrap_or_default());
    label.set_visible(text.is_some());
}
