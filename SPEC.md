# Sesh: SPEC

> "There is no safe space."
>
> A postgraduate student at IITGN, free-text answer in our campus survey, 31 Oct 2026

> "More informal interactions are needed and I'd welcome them."
>
> An IITGN faculty member, same survey, 2 Nov 2026

## The user

An IITGN student who wants to learn or do something alongside other people on campus, but does not know who is doing what nearby and finds it awkward to approach a stranger. Faculty and staff with an `@iitgn.ac.in` account use it the same way.

Today they ask friends in their own circle, turn to an LLM or videos, or post in a batch WhatsApp group where an open invite gets buried. We surveyed 64 students and 4 faculty. 86% of the students had wanted to learn from someone on campus and not asked, and the most common reason, given by 47% of them, was not knowing who knew it. All four faculty said students rarely ask about their wider work, and three would welcome more.

With Sesh they post one line on what they are doing and where, others on campus tap to walk over and join, and the app steps back once they meet.

Product detail: [docs/product/behaviour.md](docs/product/behaviour.md). Architecture: [docs/engineering/architecture.md](docs/engineering/architecture.md). All notes: [docs/README.md](docs/README.md).

## Statements

One checkable promise per row. A statement is done when every test named beside it passes and it works when tried as the user would. Tests are written `file::test_name`: `tests/<file>.rs`, or the `#[cfg(test)]` block in `src/**/<file>.rs`. Run them all with `cargo test`.

| ID | Statement | Tests |
| --- | --- | --- |
| S1 | Only `@iitgn.ac.in` accounts can sign in, and anyone else is told which accounts are allowed. | http_flows::google_sign_in_admits_iitgn_accounts_and_turns_others_away, http_flows::dev_sign_in_rejects_other_domains_and_never_stores_the_email, google::verify_id_token_outside_iitgn_is_rejected, google::verify_id_token_lookalike_domain_is_rejected, auth::verify_iitgn_email_lookalike_addresses_are_rejected |
| S2 | Email addresses are never shown on any page or kept on the server. | http_flows::email_addresses_are_never_shown_on_any_page_or_kept_on_the_server, http_flows::dev_sign_in_rejects_other_domains_and_never_stores_the_email |
| S3 | Sesh never asks the phone for its location. | http_flows::app_scripts_never_ask_for_location, http_flows::manifest_icons_and_security_headers_are_served |
| S4 | A seat in an upcoming sesh can be reserved before the host checks in, and seat holders are told when it goes live. | domain_lifecycle::scheduled_sesh_allows_reserving_a_seat_and_notifies_when_host_checks_in |
| S5 | A host cannot check in more than 10 minutes before the start. | domain_lifecycle::check_in_before_the_window_opens_is_rejected, http_flows::early_check_in_is_refused_with_a_reason |
| S6 | A scheduled sesh is cancelled if its host has not checked in 15 minutes after the start, and the host is told why. | domain_lifecycle::scheduled_sesh_without_check_in_is_cancelled_after_15_minutes_and_the_host_is_told |
| S7 | A sesh leaves every board as soon as its time is up or its host ends it. | domain_lifecycle::sesh_reaching_its_end_time_leaves_the_board_at_once, domain_lifecycle::host_ending_early_tells_guests_but_not_the_host, http_flows::join_code_arrival_and_early_end_lifecycle_succeeds |
| S8 | A seat not confirmed within 15 minutes is released and reopens. | domain_lifecycle::unconfirmed_seat_is_released_after_15_minutes_and_the_sesh_reopens |
| S9 | Each person on the way has their own 3-digit arrival code. | domain_lifecycle::arrival_codes_are_unique_rotate_each_minute_and_expire_after_the_grace_window, domain_lifecycle::every_arrival_code_changes_at_every_minute_and_never_repeats_another_seat |
| S10 | Arrival codes change every minute, and the old code stops working 10 seconds after a change. | domain_lifecycle::arrival_codes_are_unique_rotate_each_minute_and_expire_after_the_grace_window, domain_lifecycle::every_arrival_code_changes_at_every_minute_and_never_repeats_another_seat |
| S11 | After five wrong codes, code entry for that seat is locked, even for the right code. | domain_lifecycle::five_wrong_codes_lock_code_entry_but_the_host_can_still_confirm, http_flows::five_wrong_codes_lock_entry_even_for_the_right_code |
| S12 | After code entry locks, the host's Arrived tap still confirms the seat. | domain_lifecycle::five_wrong_codes_lock_code_entry_but_the_host_can_still_confirm |
| S13 | Nobody can host two seshes whose times overlap. | domain_lifecycle::scheduling_beyond_7_days_or_overlapping_your_own_sesh_is_rejected, domain_lifecycle::extending_into_another_hosted_sesh_is_rejected, domain_lifecycle::hosting_seshes_at_different_times_is_allowed, domain_lifecycle::checking_in_early_never_overlaps_a_sesh_still_running |
| S14 | A person holds at most one seat, and joining another sesh moves it in one step. | domain_lifecycle::joining_another_sesh_moves_the_seat, http_flows::stale_seat_urls_and_seat_switching_redirect_gracefully |
| S15 | A failed join never costs the seat a person already holds. | domain_lifecycle::failed_join_keeps_the_seat_already_held, http_flows::failed_join_of_a_full_sesh_keeps_the_existing_seat_and_explains_why |
| S16 | Two people can never both get the last seat. | concurrency::two_people_can_never_both_get_the_last_seat |
| S17 | A full sesh accepts no one until a seat frees. | domain_lifecycle::unconfirmed_seat_is_released_after_15_minutes_and_the_sesh_reopens, domain_lifecycle::failed_join_keeps_the_seat_already_held |
| S18 | A person the host removed cannot rejoin that sesh, but can still join others. | domain_lifecycle::removed_person_cannot_rejoin_that_sesh_but_can_join_others, domain_lifecycle::removal_applies_to_that_sesh_only_not_the_hosts_other_seshes |
| S19 | The board and the sesh page show no names and not how to find the host. | http_flows::public_board_hides_names_and_how_to_find_the_host, http_flows::sesh_page_hides_names_and_how_to_find_the_host_from_people_without_a_seat |
| S20 | A seat holder sees the host's first name and how to find them, and the host sees each seat holder's first name and arrival time. | http_flows::join_code_arrival_and_early_end_lifecycle_succeeds |
| S21 | Changing the place or description notifies everyone holding a seat. | domain_lifecycle::ending_a_sesh_deletes_its_linked_notices_and_names_nobody |
| S22 | Changing the end time notifies everyone holding a seat, and nobody else. | domain_lifecycle::changing_the_end_time_notifies_everyone_holding_a_seat, domain_lifecycle::scheduling_in_the_past_is_rejected_and_rescheduling_updates_times |
| S23 | An unanswered Still here? ends the sesh after 10 minutes. | domain_lifecycle::unanswered_still_here_ends_the_sesh_and_only_totals_remain |
| S24 | An unanswered Can't find host ends the sesh after 10 minutes. | domain_lifecycle::unanswered_cant_find_host_ends_the_sesh_after_10_minutes, domain_lifecycle::cant_find_host_keeps_an_earlier_still_here_deadline |
| S25 | A sesh cannot be scheduled more than 7 days ahead. | domain_lifecycle::scheduling_beyond_7_days_or_overlapping_your_own_sesh_is_rejected |
| S26 | After a sesh ends, nothing about it remains except the daily totals and a one-time notice to the people in it. | domain_lifecycle::unanswered_still_here_ends_the_sesh_and_only_totals_remain, domain_lifecycle::ending_a_sesh_deletes_its_linked_notices_and_names_nobody, http_flows::ended_sesh_leaves_no_names_on_the_hosts_board |
| S27 | A notice is deleted once shown, and an unseen one after an hour. | domain_lifecycle::notices_are_shown_once_and_expire_after_an_hour |
| S28 | A shared link opens that sesh right after sign-in. | http_flows::shared_link_opens_the_sesh_right_after_sign_in |
| S29 | An upcoming sesh can go into any calendar: iPhone, iPad, and Mac open a file with a reminder 10 minutes before, Android opens Google Calendar, and other devices pick Google, Outlook, or the file, told that Google and Outlook use their usual reminder. | http_flows::upcoming_sesh_can_be_added_to_a_calendar, calendar_sync::calendar_controls_offer_every_calendar_and_show_when_sync_is_on |
| S30 | A host can extend by any amount up to 12 hours at a time or set an exact end time. | domain_lifecycle::extend_sesh_accepts_any_amount_up_to_12_hours, domain_lifecycle::set_end_time_moves_the_end_for_the_host_only, http_flows::host_sets_an_exact_end_time_on_a_five_minute_boundary |
| S31 | Quick end choices land on a quarter hour, and typed times on 5 minutes. | http_flows::quick_ends_land_on_a_quarter_hour_and_typed_times_on_five_minutes, domain_lifecycle::times_round_to_the_nearest_step_and_clock_times_mean_the_next_one |
| S32 | Sesh starts dark, a Light or Dark choice is remembered, and the chosen appearance renders on first paint, the missing page included, with no flash of the other. | http_flows::appearance_starts_dark_and_a_choice_renders_on_first_paint |
| S33 | A restart keeps live seshes and seats. | restart::saved_board_comes_back_after_a_restart_and_ids_keep_counting, restart::failed_start_keeps_the_saved_board_for_the_next_start |
| S34 | The board saved across a restart is deleted once read, and ignored if older than 15 minutes. | restart::saved_board_comes_back_after_a_restart_and_ids_keep_counting, restart::stale_or_unreadable_saves_are_discarded_and_deleted |
| S35 | Thousands of random actions never overfill a sesh, give anyone two seats, overlap one host's seshes, or let a removed person back in, and a save and restore changes nothing. | invariants::random_actions_never_break_the_boards_promises |
| S36 | Leaving and rejoining a sesh never brings fresh code tries. | domain_lifecycle::leaving_and_rejoining_does_not_reset_the_code_tries |
| S37 | Arrival is confirmed, and Can't find host reported, only after the host checks in. | domain_lifecycle::arrival_and_cant_find_host_wait_for_the_host_to_check_in |
| S38 | A person can have at most 3 seshes on the board at once. | domain_lifecycle::a_fourth_sesh_on_the_board_is_refused, invariants::random_actions_never_break_the_boards_promises |
| S39 | A post that fails says why and keeps everything typed, including a custom end time. | http_flows::failed_post_keeps_a_custom_end_time_instead_of_resetting_it |
| S40 | Feedback reaches the team without the sender's name, Sesh keeps no copy, and a note that cannot be sent stays in the box. | http_flows::feedback_reaches_the_team_without_a_name_and_is_not_kept, http_flows::feedback_that_cannot_be_sent_keeps_the_note_and_says_why, http_flows::feedback_box_is_hidden_when_there_is_nowhere_to_send_it |
| S41 | Live updates are sent only to signed-in people. | http_flows::live_updates_are_refused_to_people_who_are_signed_out |
| S42 | A form posted from another website is refused. | http_flows::forms_posted_from_other_websites_are_refused |
| S43 | Signing out clears the display name and photo remembered on the device. | http_flows::signing_out_clears_the_name_and_photo_remembered_on_this_device |
| S44 | The post form says the seat count is for others and does not include the host. | http_flows::post_form_says_the_seat_count_does_not_include_the_host |
| S46 | An empty board says how to see joining: seshes appear there once someone posts, so ask a friend to post one. | http_flows::empty_board_explains_how_to_try_joining |
| S47 | Anyone who could take a seat in a sesh can say maybe instead. | http_flows::maybe_is_offered_wherever_a_seat_could_be_taken |
| S48 | A maybe holds no seat, and only the host sees how many maybes there are, never who. | domain_lifecycle::a_maybe_holds_no_seat_and_is_counted_for_the_host, http_flows::host_sees_how_many_said_maybe_but_not_who |
| S49 | Taking a seat in a sesh clears that person's maybe on it, and Not anymore withdraws it. | domain_lifecycle::taking_a_seat_or_withdrawing_clears_the_maybe |
| S50 | A maybe ends 30 minutes after it is said, or 30 minutes after the start for an upcoming sesh. | domain_lifecycle::a_maybe_runs_out_30_minutes_after_it_is_said_or_after_the_start |
| S51 | A person can say maybe to at most 3 seshes at once, and never to their own sesh, a full one, or one they were removed from. | domain_lifecycle::maybes_are_limited_to_three_and_refused_where_a_seat_could_not_be_taken |
| S52 | People who said maybe are told when the sesh is cancelled or ends early, and get no other notices. | domain_lifecycle::maybes_hear_only_about_cancelling_or_ending_early |
| S53 | The seat count is a number from 1 to 20, typed or set with minus and plus, and anything else is refused with the reason and everything typed kept. | http_flows::seat_count_is_a_number_from_1_to_20_set_with_a_stepper |
| S59 | A restart saves the live board even while a request is stalled halfway through an upload. | restart::stalled_upload_never_holds_up_saving_the_board |
| S60 | An arrival code never changes because someone else arrives or leaves. | domain_lifecycle::arrival_codes_never_shift_when_someone_else_arrives_or_leaves |
| S61 | One person can send at most five feedback notes an hour, and each note carries a secret the feedback sheet checks. | http_flows::feedback_is_limited_to_five_notes_an_hour_and_carries_the_sheet_secret |
| S62 | After a restart with no saved board, new seshes never take an earlier sesh's id, so an old link never opens someone else's sesh. | restart::start_without_a_saved_board_never_reuses_an_earlier_sesh_id |
| S63 | Before the host checks in, at most half the seats (rounded up) can be saved; the rest open at check-in for whoever is there, and the sesh page says how many are free now and how many open at check-in. | domain_lifecycle::only_half_the_seats_can_be_saved_before_the_host_checks_in, http_flows::upcoming_sesh_says_the_rest_of_its_seats_open_at_check_in |
| S64 | Anyone can ask for a sesh with one line, and the board lists asks below the seshes, newest first, without saying who asked. | http_flows::asking_puts_one_line_on_the_board_that_anyone_can_host |
| S65 | Anyone can say they would join an ask and take it back, and the ask shows only how many would join, counting the asker. | domain_lifecycle::an_ask_shows_how_many_would_join_and_never_who, http_flows::asking_puts_one_line_on_the_board_that_anyone_can_host |
| S66 | Hosting an ask starts the post form with its line, and once posted, everyone who asked or would join is told, the host excepted, and the ask leaves the board. | domain_lifecycle::hosting_an_ask_tells_everyone_who_wanted_it_and_takes_it_off_the_board, http_flows::asking_puts_one_line_on_the_board_that_anyone_can_host |
| S67 | A person can have at most 3 open asks, and an ask leaves the board 7 days after it was posted. | domain_lifecycle::asks_are_limited_per_person_and_leave_the_board_after_a_week, domain_lifecycle::an_ask_stays_on_the_board_for_exactly_seven_days |
| S68 | Turning on Google Calendar sync asks Google only for calendars Sesh creates, makes a calendar called Sesh, and keeps the link on the server under the person's account, in a file only the server can read, never on the device; the stored token reaches only the calendar, never the sign-in scopes. | calendar_sync::turning_sync_on_creates_the_sesh_calendar_and_keeps_the_link_on_the_server, totals_persistence::calendar_links_are_saved_privately_and_read_back_after_a_restart, totals_persistence::an_unreadable_calendar_links_file_is_never_overwritten |
| S69 | Every sesh a person hosts or holds a seat in appears in their Sesh calendar with a reminder 10 minutes before, and no entry names anyone or says how to find the host. | calendar_sync::entries_carry_the_reminder_and_name_no_one, google_calendar::entry_id_is_valid_for_google_and_stable |
| S70 | Giving up a seat removes that sesh's future entry, a sesh cancelled before it starts keeps its entry marked Cancelled, and an entry whose sesh has started is never removed or marked Cancelled. | calendar_sync::leaving_removes_the_entry_and_a_cancelled_sesh_is_marked, google_calendar::changes_entries_covers_actions_that_move_seshes_or_seats |
| S71 | Turning sync off, or ending all activity, withdraws Sesh's access and deletes the link for every device; signing out of one device leaves sync on; the Sesh calendar stays in the person's account. | calendar_sync::turning_off_withdraws_access_on_every_device_and_signing_out_leaves_sync_on |
| S72 | Opening pages on a device syncs the person's calendar at most once every two minutes. | calendar_sync::page_loads_sync_at_most_every_two_minutes |
| S73 | If Google stops accepting the link, Sesh deletes it and the person's next page, on any device, says why; if the person declines calendar access, sync stays off and they are told. | calendar_sync::a_link_google_rejects_is_deleted_and_the_next_page_says_why, calendar_sync::declining_calendar_access_keeps_sync_off_and_says_why |
| S74 | On a wide screen a picked sesh or ask opens in a pane beside the board, and Post and You open as sheets over it, yet each stays a plain link to its own page. | http_flows::wide_screens_open_seshes_and_asks_in_a_pane_and_post_and_you_as_sheets |
| S75 | Nobody is booked in two places at once: a person cannot save a seat in, or say maybe to, an upcoming sesh that overlaps one they host, or post, extend, or move a sesh they host onto the time of an upcoming sesh they hold a seat in. A live sesh is for now, so its seat never clashes. | domain_lifecycle::saving_a_seat_that_overlaps_a_sesh_you_host_is_refused, domain_lifecycle::scheduling_or_moving_a_sesh_onto_your_seat_is_refused, domain_lifecycle::saying_maybe_follows_the_one_place_rule_but_a_live_sesh_can_be_joined, http_flows::a_sesh_at_the_time_you_host_offers_no_seat_and_names_your_sesh |
| S76 | Calendar sync belongs to the person's account: once it is on, every device they use shows it on, and a change made on any device reaches the one Sesh calendar. | calendar_sync::sync_follows_the_account_to_every_device |
| S77 | A calendar link a device kept from before sync belonged to the account moves to the account on that device's next signed-in visit, and the device's copy is cleared. | google_calendar::a_device_link_from_before_moves_to_the_account, google_calendar::a_device_link_from_before_reads_back_only_for_its_own_person |
| S78 | When a host moves or stretches an upcoming sesh onto the time of a sesh one of its seat holders hosts, that seat is freed and its holder is told why; the host's change always stands. | domain_lifecycle::another_hosts_new_time_frees_a_seat_that_clashes_with_your_own_sesh, invariants::random_actions_never_break_the_boards_promises |
| S79 | A calendar sync follows only an action that changed the board, or a page load at most every two minutes per device, so refused actions never call Google. | calendar_sync::a_post_that_changes_nothing_starts_no_sync |
| S80 | Calendar syncs for one person run one at a time, each planned from the board as it is when it starts, so a sync from an earlier page load never cancels or removes an entry that a later action added. | calendar_sync::a_sync_planned_before_a_post_never_cancels_the_new_entry, calendar_sync::sync_follows_the_account_to_every_device |
| S81 | How Sesh works explains the main features in a few lines: joining, Save me a seat, Maybe, the arrival code, hosting up to 3 seshes, asking for a sesh, and Google Calendar. It opens again from You. | http_flows::how_sesh_works_explains_the_main_features_and_opens_again_from_you |
| S82 | Posting while you already have 3 seshes on the board says that is the limit and how to make room, and keeps everything typed. | http_flows::a_fourth_sesh_says_the_limit_and_how_to_make_room |
| S83 | The You page is titled with the person's display name and says they are signed in with their IITGN Google account, without showing the email. | http_flows::you_page_is_titled_with_the_name_and_shows_no_email, http_flows::changing_display_name_updates_the_you_tab_and_hosted_seshes |
| S84 | Search and the Show menu are on the board whenever it holds anything, however little, and an empty board offers only Post. | http_flows::search_appears_once_the_board_holds_anything |
| S85 | A Show menu beside search offers All, Live, Today, Later, and Asked for, with All by default. Each choice shows how many it holds, the button names the current one, Today means live seshes and those starting later today, Later means upcoming seshes after today, Asked for shows only asks, and a choice and a search work together. | http_flows::board_filters_show_live_today_later_and_asks |
| S86 | On a wide screen, the edge between the list and the pane is a named separator that the keyboard can reach, so the list can be resized. | http_flows::the_list_beside_the_pane_has_a_resize_handle |
| S87 | A shared link previews in chat apps as Sesh's own card, with its name, one line on what Sesh is, and its icon, never a sesh's line, place, or people. | http_flows::shared_sesh_link_opened_signed_out_previews_only_seshs_card |
| S88 | With `SESH_PREVIEW` on in development mode, a visitor who is not signed in becomes a new guest with a made-up first name, with no sign-in screen, stays that guest on later visits, and is called a guest on the You tab. Production ignores the setting. | http_flows::preview_signs_each_new_visitor_in_as_a_different_guest_except_in_production |

## Measured by hand, not yet a statement

- Posting takes under 15 seconds on a phone, and the board loads quickly on a slow connection. Measured locally: first visit about 17 KB in all, repeat pages about 1.5 KB. Not yet timed on a real phone network, so it is not listed above.
- Resizing the list beside the pane: dragging the edge or pressing the arrow keys on it changes the width, a double click resets it, and the width is remembered on that device. Checked in the browser on 16 Nov 2026; the project has no JavaScript test runner, so S86 covers only the separator itself.

## Changing this file

A new statement goes at the end with the next free ID, never in the middle, and names its test in the same pull request. IDs are never reused or renumbered.
