mod tests {
    use super::*;

    fn build_picker() -> PickerData {
        let entries = vec![
            PickerEntry::new("invoice", vec![]).with_fields(vec![
                PickerField::new("profile", "finance"),
                PickerField::new("dependency", "customer department"),
            ]),
            PickerEntry::new("customer", vec![]).with_fields(vec![
                PickerField::new("profile", "finance"),
                PickerField::new("dependency", ""),
            ]),
            PickerEntry::new("shipment", vec![]).with_fields(vec![
                PickerField::new("profile", "ops"),
                PickerField::new("dependency", "warehouse"),
            ]),
        ];

        let mut picker = PickerData::with_entries(entries);
        picker.set_scopes(vec![
            PickerScope::new("table", "Table", vec!["label".to_string()])
                .with_completion_key("label"),
            PickerScope::new("profile", "Profile", vec!["profile".to_string()])
                .with_completion_key("profile"),
            PickerScope::new("dependency", "Dependency", vec!["dependency".to_string()])
                .with_aliases(["dep"])
                .with_completion_key("dependency"),
        ]);
        picker
    }

    #[test]
    fn plain_query_filters_entries() {
        let mut picker = build_picker();
        picker.input.set_text("invoice");
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn scoped_query_filters_matching_field() {
        let mut picker = build_picker();
        picker.input.set_text("%dependency department");
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn repeated_scoped_clauses_filter_with_and_logic() {
        let mut picker = build_picker();
        picker
            .input
            .set_text("invoice %profile finance %dependency customer");
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn scope_aliases_are_supported() {
        let mut picker = build_picker();
        picker.input.set_text("%dep customer");
        picker.refresh_filter();

        assert_eq!(picker.filtered_len(), 1);
        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn selects_matching_source_index_after_filtering() {
        let mut picker = build_picker();
        picker.set_selected_source_index(Some(1));

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("customer")
        );
    }

    #[test]
    fn selected_entry_exposes_inline_suffix_for_prefix_query() {
        let mut picker = build_picker();
        picker.input.set_text("inv");
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("oice"));
    }

    #[test]
    fn default_inline_suffix_prefers_completion_field() {
        let entries = vec![
            PickerEntry::new("very long database row label", vec![]).with_fields(vec![
                PickerField::new("completion", "very long database..."),
            ]),
        ];
        let picker = PickerData::<()>::with_entries(entries);

        assert_eq!(
            picker.input.suggestion_suffix(),
            Some("very long database...")
        );
    }

    #[test]
    fn empty_query_exposes_selected_entry_as_initial_suffix() {
        let picker = build_picker();

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
        assert_eq!(picker.input.suggestion_suffix(), Some("invoice"));
    }

    #[test]
    fn inline_suffix_uses_unicode_boundary_after_case_folded_prefix() {
        let entries = vec![PickerEntry::new("İstanbul", vec![])];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.input.set_text("i");
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("stanbul"));
    }

    #[test]
    fn autocomplete_selected_accepts_highlighted_suffix() {
        let mut picker = build_picker();
        picker.input.set_text("inv");
        picker.refresh_filter();

        let outcome = picker.autocomplete_selected();

        assert_eq!(outcome, TextInputEventOutcome::Handled);
        assert_eq!(picker.input.text(), "invoice");
        assert_eq!(picker.input.suggestion_suffix(), None);
    }

    #[test]
    fn moving_selection_updates_inline_suffix() {
        let entries = vec![
            PickerEntry::new("apple", vec![]),
            PickerEntry::new("ananas", vec![]),
        ];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.input.set_text("a");
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("pple"));

        picker.move_down();

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("ananas")
        );
        assert_eq!(picker.input.suggestion_suffix(), Some("nanas"));
    }

    #[test]
    fn moving_selection_updates_initial_inline_suffix() {
        let entries = vec![
            PickerEntry::new("apple", vec![]),
            PickerEntry::new("ananas", vec![]),
        ];
        let mut picker = PickerData::<()>::with_entries(entries);

        assert_eq!(picker.input.suggestion_suffix(), Some("apple"));

        picker.move_down();

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("ananas")
        );
        assert_eq!(picker.input.suggestion_suffix(), Some("ananas"));
    }

    #[test]
    fn setting_filtered_selection_updates_inline_suffix() {
        let entries = vec![
            PickerEntry::new("apple", vec![]),
            PickerEntry::new("ananas", vec![]),
        ];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.input.set_text("a");
        picker.refresh_filter();

        picker.set_selected_filtered_index(Some(1));

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("ananas")
        );
        assert_eq!(picker.input.suggestion_suffix(), Some("nanas"));
    }

    #[test]
    fn deleting_accepted_completion_recomputes_inline_suffix() {
        let entries = vec![
            PickerEntry::new("apple", vec![]),
            PickerEntry::new("ananas", vec![]),
        ];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.input.set_text("app");
        picker.refresh_filter();

        assert_eq!(
            picker.autocomplete_selected(),
            TextInputEventOutcome::Handled
        );
        assert_eq!(picker.input.text(), "apple");

        for _ in 0..4 {
            picker.pop_char();
        }

        assert_eq!(picker.input.text(), "a");
        assert_eq!(picker.input.suggestion_suffix(), Some("pple"));

        picker.move_down();

        assert_eq!(picker.input.suggestion_suffix(), Some("nanas"));
    }

    #[test]
    fn percent_opens_scope_suggestions() {
        let mut picker = build_picker();
        picker.input.set_text("%");
        picker.refresh_filter();

        assert!(picker.input.is_suggestions_open());
        assert_eq!(
            picker
                .input
                .suggestions()
                .iter()
                .map(|suggestion| suggestion.value_to_store.as_str())
                .collect::<Vec<_>>(),
            vec!["%table ", "%profile ", "%dependency "]
        );
    }

    #[test]
    fn exit_is_consumed_by_nested_suggestions_then_bubbles_from_picker() {
        let mut picker = build_picker();
        picker.input.set_text("%");
        picker.refresh_filter();

        assert_eq!(
            picker
                .handle_interaction_intent(InteractionIntent::Exit)
                .routing,
            ActionRouting::Handled
        );
        assert!(!picker.input.is_suggestions_open());
        assert_eq!(
            picker
                .handle_interaction_intent(InteractionIntent::Exit)
                .routing,
            ActionRouting::Continue
        );
    }

    // --- Characterization: picker row/suggestion layering. ---
    //
    // The client used to spell this out inline: check `is_suggestions_open`,
    // then either autocomplete or act on the selected row. That decision now
    // belongs to the picker, so it is pinned here.

    #[test]
    fn select_intent_autocompletes_while_suggestions_are_open() {
        let mut picker = build_picker();
        picker.input.set_text("%p");
        picker.refresh_filter();
        assert!(picker.input.is_suggestions_open());

        assert_eq!(
            picker
                .handle_interaction_intent(InteractionIntent::Select)
                .routing,
            ActionRouting::Handled
        );
        assert!(picker.input.current_text().starts_with("%profile"));
        assert!(!picker.input.is_suggestions_open());
    }

    #[test]
    fn move_intent_walks_suggestions_before_rows() {
        let mut picker = build_picker();
        picker.input.set_text("%");
        picker.refresh_filter();
        assert!(picker.input.is_suggestions_open());

        let selected_row = picker.rows.selected_visible_index();
        picker.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next));

        assert!(picker.input.is_suggestions_open());
        assert_eq!(
            picker.rows.selected_visible_index(),
            selected_row,
            "movement inside the suggestion dropdown must not move the row selection"
        );
    }

    #[test]
    fn move_intent_walks_rows_when_no_suggestions_are_open() {
        let mut picker = build_picker();
        picker.refresh_filter();
        assert!(!picker.input.is_suggestions_open());
        assert_eq!(picker.rows.selected_visible_index(), Some(0));

        picker.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next));
        assert_eq!(picker.rows.selected_visible_index(), Some(1));
        picker.handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Previous));
        assert_eq!(picker.rows.selected_visible_index(), Some(0));
    }

    // A picker that has nothing to move through or select lets the intent
    // out so the focus manager can act on it — otherwise Tab and Enter are
    // swallowed by an empty picker and focus can never leave it.

    #[test]
    fn move_intent_bubbles_when_there_is_nothing_to_move_through() {
        let mut picker = build_picker();
        picker.input.set_text("zzzzz-no-such-entry");
        picker.refresh_filter();
        assert_eq!(picker.filtered_len(), 0);

        assert_eq!(
            picker
                .handle_interaction_intent(InteractionIntent::Move(InteractionMovement::Next,))
                .routing,
            ActionRouting::Continue
        );
    }

    #[test]
    fn select_intent_bubbles_when_no_row_is_selected() {
        let mut picker = build_picker();
        picker.input.set_text("zzzzz-no-such-entry");
        picker.refresh_filter();
        assert!(picker.selected_entry().is_none());

        assert_eq!(
            picker
                .handle_interaction_intent(InteractionIntent::Select)
                .routing,
            ActionRouting::Continue
        );
    }

    #[test]
    fn autocomplete_selected_accepts_scope_suggestion() {
        let mut picker = build_picker();
        picker.input.set_text("%p");
        picker.refresh_filter();

        let outcome = picker.autocomplete_selected();

        assert_eq!(outcome, TextInputEventOutcome::Handled);
        assert_eq!(picker.input.text(), "%profile ");
        assert!(!picker.input.is_suggestions_open());
    }

    #[test]
    fn scoped_clause_exposes_trailing_suffix_for_active_scope() {
        let mut picker = build_picker();
        picker.input.set_text("%profile fin");
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("ance"));
    }

    #[test]
    fn scoped_clause_with_trailing_space_exposes_value_suffix() {
        let mut picker = build_picker();
        picker.input.set_text("%profile ");
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("finance"));

        let outcome = picker.autocomplete_selected();

        assert_eq!(outcome, TextInputEventOutcome::Handled);
        assert_eq!(picker.input.text(), "%profile finance");
    }

    #[test]
    fn refresh_filter_experimentally_normalizes_picker_query_spaces() {
        let mut picker = build_picker();
        picker.input.set_text("  invoice   %profile   finance  ");
        picker.refresh_filter();

        assert_eq!(picker.input.text(), "invoice %profile finance ");
    }

    #[test]
    fn experimental_space_normalization_keeps_cursor_in_logical_position() {
        let mut picker = build_picker();
        picker.input.set_text("invoice  %profile");
        picker.input.set_cursor_position(9);
        picker.refresh_filter();

        assert_eq!(picker.input.text(), "invoice %profile");
        assert_eq!(picker.input.cursor_position(), 8);
    }

    #[test]
    fn autocomplete_after_extra_spaces_uses_normalized_query() {
        let mut picker = build_picker();
        picker.input.set_text("%profile  ");
        picker.refresh_filter();

        let outcome = picker.autocomplete_selected();

        assert_eq!(outcome, TextInputEventOutcome::Handled);
        assert_eq!(picker.input.text(), "%profile finance");
    }

    #[test]
    fn scoped_clause_can_limit_values() {
        let entries = vec![
            PickerEntry::new("amount", vec![]).with_fields(vec![
                PickerField::new("table", "invoice"),
                PickerField::new("column", "amount"),
            ]),
            PickerEntry::new("bonus", vec![]).with_fields(vec![
                PickerField::new("table", "department"),
                PickerField::new("column", "bonus"),
            ]),
        ];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.set_scopes(vec![
            PickerScope::new("table", "Table", vec!["table".to_string()])
                .with_completion_key("table")
                .with_value_token_limit(1),
            PickerScope::new("column", "Column", vec!["column".to_string()])
                .with_completion_key("column")
                .with_value_token_limit(1),
        ]);
        picker.input.set_text("%table department bo".to_string());
        picker.refresh_filter();

        let labels = picker
            .visible_entries()
            .map(|(_, entry)| entry.label.as_str())
            .collect::<Vec<_>>();

        assert_eq!(labels, vec!["bonus"]);

        picker.input.set_text("%table department ".to_string());
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("bonus"));
    }

    #[test]
    fn suppressed_scope_value_hides_inline_suffix() {
        let entries = vec![
            PickerEntry::new("customer:1", vec![])
                .with_fields(vec![PickerField::new("target", "customer_id")]),
        ];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.set_scopes(vec![
            PickerScope::new("target", "Target", vec!["target".to_string()])
                .with_completion_key("target")
                .with_command_argument()
                .with_suppressed_value_completion(),
        ]);

        // Typing a value for the suppressed scope must not surface a suffix.
        picker.input.set_text("%target cust".to_string());
        picker.refresh_filter();
        assert_eq!(picker.input.suggestion_suffix(), None);

        // Trailing space after a required argument starts final-option completion.
        picker.input.set_text("%target customer_id ".to_string());
        picker.refresh_filter();
        assert_eq!(picker.input.suggestion_suffix(), Some("customer:1"));

        // The bare scope token (no value yet) still completes.
        picker.input.set_text("%target ".to_string());
        picker.refresh_filter();
        assert_eq!(picker.input.suggestion_suffix(), Some("customer_id"));
    }

    #[test]
    fn suppressed_required_scope_allows_option_suffix_after_argument_space() {
        let entries = vec![
            PickerEntry::new("customer:1", vec![])
                .with_fields(vec![PickerField::new("target", "customer_id")]),
        ];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.set_scopes(vec![
            PickerScope::new("target", "Target", vec!["target".to_string()])
                .with_completion_key("target")
                .with_command_argument()
                .with_suppressed_value_completion(),
        ]);

        picker.input.set_text("%target customer_id ".to_string());
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), Some("customer:1"));
    }

    #[test]
    fn replacement_scope_autocomplete_replaces_freeform_value() {
        let entries = vec![PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("data", "Acme Bratislava"),
        ])];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.set_scopes(vec![
            PickerScope::new("data", "Data", vec!["data".to_string()])
                .with_completion_key("record_id")
                .with_suppressed_value_completion()
                .with_value_replacement_completion(),
        ]);

        picker.input.set_text("%data Acme".to_string());
        picker.refresh_filter();

        assert_eq!(picker.input.suggestion_suffix(), None);
        assert_eq!(
            picker.autocomplete_selected(),
            TextInputEventOutcome::Handled
        );
        assert_eq!(picker.input.text(), "%data 3");
    }

    #[test]
    fn replacement_scope_autocomplete_preserves_previous_scopes() {
        let entries = vec![PickerEntry::new("customer:3", vec![]).with_fields(vec![
            PickerField::new("record_id", "3"),
            PickerField::new("target", "customer_id"),
            PickerField::new("data", "Acme Bratislava"),
        ])];
        let mut picker = PickerData::<()>::with_entries(entries);
        picker.set_scopes(vec![
            PickerScope::new("target", "Target", vec!["target".to_string()])
                .with_completion_key("target")
                .with_command_argument()
                .with_suppressed_value_completion(),
            PickerScope::new("data", "Data", vec!["data".to_string()])
                .with_completion_key("record_id")
                .with_suppressed_value_completion()
                .with_value_replacement_completion(),
        ]);

        picker
            .input
            .set_text("%target customer_id %data Acme".to_string());
        picker.refresh_filter();

        assert_eq!(
            picker.autocomplete_selected(),
            TextInputEventOutcome::Handled
        );
        assert_eq!(picker.input.text(), "%target customer_id %data 3");
    }

    #[test]
    fn fuzzy_query_prefers_exact_label_over_secondary_field_match() {
        let entries = vec![
            PickerEntry::new("finance", vec![])
                .with_fields(vec![PickerField::new("profile", "ops")]),
            PickerEntry::new("invoice", vec![])
                .with_fields(vec![PickerField::new("profile", "finance")]),
        ];

        let mut picker = PickerData::<()>::with_entries(entries);
        picker.input.set_text("finance");
        picker.refresh_filter();

        let labels = picker
            .visible_entries()
            .map(|(_, entry)| entry.label.as_str())
            .collect::<Vec<_>>();

        assert_eq!(labels, vec!["finance", "invoice"]);
    }

    #[test]
    fn fuzzy_query_matches_abbreviated_label() {
        let mut picker = build_picker();
        picker.input.set_text("invc");
        picker.refresh_filter();

        assert_eq!(
            picker.selected_entry().map(|entry| entry.label.as_str()),
            Some("invoice")
        );
    }

    #[test]
    fn implicit_scope_filters_when_query_has_no_explicit_scope() {
        let mut picker = build_picker();
        picker.set_implicit_scope("profile", "finance");

        let mut labels: Vec<_> = picker
            .visible_entries()
            .map(|(_, entry)| entry.label.as_str())
            .collect();
        labels.sort(); // Make comparison order-independent

        assert_eq!(labels, vec!["customer", "invoice"]);
    }

    #[test]
    fn explicit_scope_overrides_implicit_scope_of_same_token() {
        let mut picker = build_picker();
        picker.set_implicit_scope("profile", "finance");
        picker.input.set_text("%profile ops");
        picker.refresh_filter();

        let labels = picker
            .visible_entries()
            .map(|(_, entry)| entry.label.as_str())
            .collect::<Vec<_>>();

        assert_eq!(labels, vec!["shipment"]);
    }

    #[test]
    fn bare_scoped_clause_filters_to_entries_with_matching_scope_fields() {
        let mut picker = build_picker();
        picker.input.set_text("%dependency");
        picker.refresh_filter();

        let labels = picker
            .visible_entries()
            .map(|(_, entry)| entry.label.as_str())
            .collect::<Vec<_>>();

        assert_eq!(labels, vec!["invoice", "shipment"]);
    }
}
