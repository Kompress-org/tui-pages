// benches/phonenumber.rs
use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use ratatui::{Terminal, backend::TestBackend};
use tui_pages::canvas::{
    DataProvider, DefaultCanvasTheme, FieldSemantic, FormEditor, PhoneNumberCountry,
    PhoneNumberDisplayMode, PhoneNumberField, render_canvas,
};

struct PhoneForm {
    values: Vec<String>,
    semantics: Vec<PhoneNumberField>,
}

impl PhoneForm {
    fn populated() -> Self {
        Self {
            values: vec![
                "+421 905 123 456".into(),
                "0905 123 456".into(),
                "+1 202 555 0123".into(),
                "+44 20 7946 0958".into(),
                "+33 1 42 68 53 00".into(),
            ],
            semantics: vec![
                PhoneNumberField::international(),
                PhoneNumberField::with_default_country(PhoneNumberCountry::SK)
                    .display_mode(PhoneNumberDisplayMode::National),
                PhoneNumberField::with_default_country(PhoneNumberCountry::US),
                PhoneNumberField::with_default_country(PhoneNumberCountry::GB)
                    .display_mode(PhoneNumberDisplayMode::E164),
                PhoneNumberField::with_default_country(PhoneNumberCountry::FR)
                    .display_mode(PhoneNumberDisplayMode::Rfc3966),
            ],
        }
    }

    fn empty_slovak() -> Self {
        Self {
            values: vec![String::new()],
            semantics: vec![PhoneNumberField::with_default_country(
                PhoneNumberCountry::SK,
            )],
        }
    }
}

impl DataProvider for PhoneForm {
    fn field_count(&self) -> usize {
        self.values.len()
    }

    fn field_name(&self, index: usize) -> &str {
        const NAMES: [&str; 5] = ["International", "Slovakia", "US", "UK", "France"];
        NAMES.get(index).copied().unwrap_or("")
    }

    fn field_value(&self, index: usize) -> &str {
        &self.values[index]
    }

    fn set_field_value(&mut self, index: usize, value: String) {
        self.values[index] = value;
    }

    fn field_semantic(&self, index: usize) -> Option<&dyn FieldSemantic> {
        self.semantics
            .get(index)
            .map(|semantic| semantic as &dyn FieldSemantic)
    }
}

fn semantic_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group("phonenumber/semantic");
    let slovak = PhoneNumberField::with_default_country(PhoneNumberCountry::SK);

    for (name, value) in [
        ("valid_national", "0905 123 456"),
        ("valid_international", "+421 905 123 456"),
        ("incomplete", "+42"),
        ("invalid", "0905 123 456 999 999"),
    ] {
        group.bench_with_input(BenchmarkId::new("validate", name), value, |b, value| {
            b.iter(|| black_box(slovak.validate(black_box(value))))
        });
    }

    group.bench_function("display_value", |b| {
        b.iter(|| black_box(slovak.display_value(black_box("0905 123 456"))))
    });
    group.bench_function("display_position", |b| {
        b.iter(|| black_box(slovak.display_position(black_box("0905 123 456"), black_box(7))))
    });
    group.bench_function("diagnostics_invalid", |b| {
        b.iter(|| black_box(slovak.diagnostics(black_box("0905 123 456 999 999"))))
    });
    group.finish();
}

fn editor_benchmarks(c: &mut Criterion) {
    let mut group = c.benchmark_group("phonenumber/editor");
    let mut editor = FormEditor::new(PhoneForm::empty_slovak());
    editor.enter_edit_mode();
    editor.set_history_enabled(false);

    group.bench_function("type_slovak_number", |b| {
        b.iter(|| {
            editor.set_current_field_value(String::new());
            for character in "0905123456".chars() {
                editor
                    .insert_char(black_box(character))
                    .expect("insert digit");
            }
            black_box(editor.current_text());
        })
    });

    group.finish();
}

fn render_benchmarks(c: &mut Criterion) {
    let editor = FormEditor::new(PhoneForm::populated());
    let backend = TestBackend::new(100, 12);
    let mut terminal = Terminal::new(backend).expect("test terminal");
    let theme = DefaultCanvasTheme;

    c.bench_function("phonenumber/render/five_populated_fields", |b| {
        b.iter(|| {
            black_box(
                terminal
                    .draw(|frame| {
                        render_canvas(frame, frame.area(), black_box(&editor), black_box(&theme));
                    })
                    .expect("render phone form"),
            );
        })
    });
}

criterion_group!(
    phonenumber,
    semantic_benchmarks,
    editor_benchmarks,
    render_benchmarks
);
criterion_main!(phonenumber);
