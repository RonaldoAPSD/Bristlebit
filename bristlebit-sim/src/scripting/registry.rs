// scripting/registry.rs — the Rhai function-registration table (Rhai name
// -> ScriptCtx method) for `ScriptEngine::new`.
//
// Split out of engine.rs at 7A-10 (docs/bristlebit-master-plan.md §5.1, R43):
// 7A-9's `cargo fmt --all` alone (no logic change) pushed engine.rs to
// 790/750 lines (CLAUDE.md's hard limit). This ~140-line sequence is pure
// mechanical wiring, the lowest-risk piece to pull into its own file — same
// calls, same order, same section comments, nothing renamed or resequenced.

use super::api::ScriptCtx;
use super::numbers::Functions;

// Each function is here once, whatever kind of number a script writes: `numbers.rs`
// says how. Before step 1-20 most were here twice, and a call that mixed `1` and `1.0`
// was not found (R31, R239).
pub(super) fn register_all(to: &mut Functions) {
    // Step 9-1: push_scene/pop_scene/current_scene/... (scripting/scene.rs).
    super::scene::register(to);
    // Step 9-2: set_camera_target/set_camera_zoom/... (scripting/camera.rs).
    super::camera::register(to);
    // Step 9-3: menu_open/draw_dialogue/... (scripting/widgets.rs).
    super::widgets::register(to);
    super::sprite::register(to); // Step 9-7
    super::tiles::register(to); // Step 9.5-1
    super::fov_api::register(to); // Step 9.5-2
    super::data::register(to); // Step 9.5-5
    super::players::register(to); // Step 9.6-1
    super::tactics::register(to); // Step 9.6-2
    super::overlay::register(to); // Step 9.6-3
    super::locals::register(to); // Step 9.6-4
    to.add("get_x", ScriptCtx::get_x);
    to.add("get_y", ScriptCtx::get_y);
    to.add("get_position", ScriptCtx::get_position);
    to.add("get_vel_x", ScriptCtx::get_vel_x);
    to.add("get_vel_y", ScriptCtx::get_vel_y);
    to.add("get_velocity", ScriptCtx::get_velocity);
    to.add("get_tag", ScriptCtx::get_tag);
    to.add("set_tag", ScriptCtx::set_tag);
    to.add("has_tag", ScriptCtx::has_tag);
    to.add("set_script", ScriptCtx::set_script);
    to.add("get_glyph", ScriptCtx::get_glyph);
    to.add("get_color", ScriptCtx::get_color);
    to.add("get_texture", ScriptCtx::get_texture);
    to.add("find_by_tag", ScriptCtx::find_by_tag);
    to.add("find_all_by_tag", ScriptCtx::find_all_by_tag);
    to.add("is_held", ScriptCtx::is_held);
    to.add("just_pressed", ScriptCtx::just_pressed);
    to.add("get_spawn_point", ScriptCtx::get_spawn_point);
    to.add("get_delta", ScriptCtx::get_delta);
    to.add("get_elapsed", ScriptCtx::get_elapsed);
    to.add("set_velocity", ScriptCtx::set_velocity);
    to.add("set_position", ScriptCtx::set_position);
    to.add("set_glyph", ScriptCtx::set_glyph);
    to.add("set_tint", ScriptCtx::set_tint);
    to.add("set_texture", ScriptCtx::set_texture);
    to.add("despawn", ScriptCtx::despawn);
    to.add("spawn_entity", ScriptCtx::spawn_entity);
    to.add("spawn_entity", ScriptCtx::spawn_entity_full);
    to.add("load_level", ScriptCtx::load_level);
    to.add("load_level", ScriptCtx::load_level_at);
    to.add("log", ScriptCtx::log);
    to.add("draw_hud", ScriptCtx::draw_hud_f);
    to.add("draw_menu", ScriptCtx::draw_menu_f);
    to.add("draw_panel", ScriptCtx::draw_panel_f);
    to.add("play_sound", ScriptCtx::play_sound);
    to.add("play_sound_at", ScriptCtx::play_sound_at);
    to.add("play_music", ScriptCtx::play_music);
    to.add("stop_music", ScriptCtx::stop_music);
    to.add("emit_particles", ScriptCtx::emit_particles);
    to.add("set_global", ScriptCtx::set_global);
    to.add("get_global", ScriptCtx::get_global);
    to.add("has_global", ScriptCtx::has_global);
    to.add("remove_global", ScriptCtx::remove_global);
    to.add("add_global", ScriptCtx::add_global);
    to.add("random_int", ScriptCtx::random_int);
    to.add("set_random_seed", ScriptCtx::set_random_seed); // Step 9.5-3
    to.add("random_float", ScriptCtx::random_float);
    to.add("random_bool", ScriptCtx::random_bool);
    to.add("random_choice", ScriptCtx::random_choice);
    to.add("get_entity_at", ScriptCtx::get_entity_at);
    to.add("is_solid_at", ScriptCtx::is_solid_at);
    to.add("find_entities_in_rect", ScriptCtx::find_entities_in_rect);
    to.add("get_distance", ScriptCtx::get_distance);
    to.add("get_angle_to", ScriptCtx::get_angle_to);
    to.add("entity_exists", ScriptCtx::entity_exists);
    to.add("count_by_tag", ScriptCtx::count_by_tag);
    to.add("get_collider_w", ScriptCtx::get_collider_w);
    to.add("get_collider_h", ScriptCtx::get_collider_h);
    to.add("set_collider_size", ScriptCtx::set_collider_size);
    to.add("is_collider_solid", ScriptCtx::is_collider_solid);
    to.add("set_collider_solid", ScriptCtx::set_collider_solid);
    to.add("is_visible", ScriptCtx::is_visible);
    to.add("set_visible", ScriptCtx::set_visible);
    to.add("get_layer_order", ScriptCtx::get_layer_order);
    to.add("set_layer_order", ScriptCtx::set_layer_order_f);
    to.add("get_mouse_x", ScriptCtx::get_mouse_x);
    to.add("get_mouse_y", ScriptCtx::get_mouse_y);
    to.add("mouse_left_pressed", ScriptCtx::mouse_left_pressed);
    to.add("mouse_right_pressed", ScriptCtx::mouse_right_pressed);
    to.add("mouse_left_held", ScriptCtx::mouse_left_held);
    to.add("mouse_right_held", ScriptCtx::mouse_right_held);
    to.add("get_mouse_world_x", ScriptCtx::get_mouse_world_x);
    to.add("get_mouse_world_y", ScriptCtx::get_mouse_world_y);
    to.add("get_camera_x", ScriptCtx::get_camera_x);
    to.add("get_camera_y", ScriptCtx::get_camera_y);
    to.add("set_camera", ScriptCtx::set_camera);
    to.add("shake_camera", ScriptCtx::shake_camera);
    to.add("set_persistent", ScriptCtx::set_persistent);
    to.add("get_persistent", ScriptCtx::get_persistent);
    to.add("has_persistent", ScriptCtx::has_persistent);
    to.add("clear_persistent", ScriptCtx::clear_persistent);
    to.add("clear_all_persistent", ScriptCtx::clear_all_persistent);
    to.add("add_persistent", ScriptCtx::add_persistent);
    to.add("draw_box", ScriptCtx::draw_box_f);
    to.add("fill_rect", ScriptCtx::fill_rect_f);
    to.add("clear_hud", ScriptCtx::clear_hud);
    to.add("save_game", ScriptCtx::save_game);
    to.add("load_game", ScriptCtx::load_game);
    to.add("get_collider_layer", ScriptCtx::get_collider_layer);
    to.add("set_collider_layer", ScriptCtx::set_collider_layer);
    to.add("is_collider_locked", ScriptCtx::is_collider_locked);
    to.add("set_collider_locked", ScriptCtx::set_collider_locked);
    to.add("get_collider_mask", ScriptCtx::get_collider_mask);
    to.add("set_collider_mask", ScriptCtx::set_collider_mask);
    to.add("set_collider_hits_nothing", ScriptCtx::set_collider_hits_nothing);
    to.add("collider_hits_nothing", ScriptCtx::collider_hits_nothing);
    to.add("raycast", ScriptCtx::raycast);
    to.add("get_path", ScriptCtx::get_path);
    // 7.5-6 (docs/bristlebit-master-plan.md §5.6): 6-arg overloads (adds
    // `diagonal: bool`) under the same "get_path" name — same arity-
    // overload mechanism `spawn_entity` already uses.
    to.add("get_path", ScriptCtx::get_path_diag);
    to.add("reachable_within", ScriptCtx::reachable_within);
    // Step 8-1 (docs/bristlebit-master-plan.md §5.7): static tiles live in a
    // `Tilemap` now — these two read what a wall/floor entity's own id
    // used to give a script access to.
    to.add("is_tilemap", ScriptCtx::is_tilemap);
    to.add("get_tile_tag", ScriptCtx::get_tile_tag);
    to.add("get_viewport_width", ScriptCtx::get_viewport_width);
    to.add("get_viewport_height", ScriptCtx::get_viewport_height);
    to.add("start_timer", ScriptCtx::start_timer);
    to.add("timer_done", ScriptCtx::timer_done);
    to.add("cancel_timer", ScriptCtx::cancel_timer);
    to.add("set_var", ScriptCtx::set_var);
    to.add("get_var", ScriptCtx::get_var);
    to.add("has_var", ScriptCtx::has_var);
    to.add("remove_var", ScriptCtx::remove_var);
    to.add("add_var", ScriptCtx::add_var);
    to.add("get_parent", ScriptCtx::get_parent);
    to.add("set_parent", ScriptCtx::set_parent);
    to.add("set_parent_keep_world", ScriptCtx::set_parent_keep_world);
    to.add("get_world_x", ScriptCtx::get_world_x);
    to.add("get_world_y", ScriptCtx::get_world_y);

    // V0.5 Gamepad Extensions
    to.add("gp_is_held", ScriptCtx::gp_is_held);
    to.add("gp_just_pressed", ScriptCtx::gp_just_pressed);
    to.add("gp_axis", ScriptCtx::gp_axis);

    // Phase 3: named animation clips
    to.add("register_clip", ScriptCtx::register_clip);
    to.add("play_clip", ScriptCtx::play_clip);
    to.add("play_clip_once", ScriptCtx::play_clip_once);
    to.add("stop_clip", ScriptCtx::stop_clip);
    to.add("set_clip_speed", ScriptCtx::set_clip_speed);
    to.add("get_frame", ScriptCtx::get_frame);
    to.add("set_frame", ScriptCtx::set_frame);
    to.add("clip_finished", ScriptCtx::clip_finished);

    // Phase 3 Step 3e: lets a script (or its author) detect which
    // breaking-change generation of the API it's running against.
    to.add("api_version", ScriptCtx::api_version);

    // Step 5e: the command boundary (docs/bristlebit-phase5-plan.md) —
    // `submit` is meaningful only inside `on_input`; `command_action`/
    // `command_param` read back whatever the entity's own `on_input`
    // pass queued for it, once `on_update` runs.
    to.add("submit", ScriptCtx::submit);
    // 7.5-6 already added a 6-arg get_path overload this same way; this is
    // the same arity-overload mechanism for submit's own optional cost
    // (Step 7.5-7, docs/bristlebit-master-plan.md §5.6).
    to.add("submit", ScriptCtx::submit_with_cost);
    to.add("command_action", ScriptCtx::command_action);
    to.add("command_param", ScriptCtx::command_param);

    // Step 5f: the turn scheduler (docs/bristlebit-phase5-plan.md) —
    // `ctx.trigger_turn` is gone, replaced by `act`.
    to.add("act", ScriptCtx::act);
    to.add("get_turn_number", ScriptCtx::get_turn_number);
    to.add("get_speed", ScriptCtx::get_speed);
    to.add("set_speed", ScriptCtx::set_speed);
    to.add("make_actor", ScriptCtx::make_actor_f);

    // Step 7.5-4 (docs/bristlebit-master-plan.md §5.6): data-driven actor
    // stats/tint — `TileRecord.actor.stats`/`tint_aware`/`tint_asleep`,
    // read at runtime so one shared `enemy.rhai` can serve every role.
    to.add("get_stat", ScriptCtx::get_stat);
    to.add("get_tint_aware", ScriptCtx::get_tint_aware);
    to.add("get_tint_asleep", ScriptCtx::get_tint_asleep);

    // Phase 5.5 Part 3: the animation queue (docs/bristlebit-phase5.5-plan.md).
    to.add("animate_move", ScriptCtx::animate_move);
    to.add("animate_flash", ScriptCtx::animate_flash);
    to.add("animate_shake", ScriptCtx::animate_shake);
    to.add("is_animating", ScriptCtx::is_animating);
}
