# How RAVL builds and solves the linear flight-dynamics system

AVL's MODE menu (`amode.f`) linearizes the equations of motion about a trimmed run case and prints the eigenmodes. RAVL ports it in `crates/ravl-dyn` line by line where AVL prints numbers or text, and adds what AVL leaves to its plots or to the user: left eigenvectors, mode names and time scales, sensitivities, and time and frequency responses. This page names the Rust items behind each part and the tests that pin them.

## The state and the system

The state has twelve entries in AVL's order (`ravl_dyn::sysmat::je`): forward speed `u`, vertical speed `w`, pitch rate `q`, pitch angle `theta`, side speed `v`, roll rate `p`, yaw rate `r`, bank angle `phi`, then the earth positions `x`, `y`, `z` and the heading `psi`. The system is `x' = A x + B delta`, with one column of `B` per control. The positions and the heading never act back on the motion, so `A` is singular and the eight dynamic states hold every nonzero eigenvalue.

## The parts

| Part | What AVL does | RAVL | Tests |
|---|---|---|---|
| Run-case parameters | `PARVAL` indices (`IPALFA` ... `IPZUSE`), the run-case table `RUNLST` | `ravl_dyn::sysmat::ip`, `ravl_dyn::listing::run_list` | `crates/ravl-dyn/tests/sysmat_port.rs::sysmat_equals_avls_on_every_run_case` |
| Well-posed check | `RUNCHK`: a run case whose variables share a constraint is skipped | `ravl_dyn::runchk::run_check`, `ravl_dyn::runchk::ill_posed_message` | `crates/ravl-dyn/tests/runchk.rs::every_sample_run_case_passes`, `crates/ravl-dyn/tests/runchk.rs::mode_skips_the_shared_case_as_avl_prints_it`, `crates/ravl-dyn/tests/runchk.rs::fails_iff_an_index_repeats` |
| System matrices | `SYSMAT` (the `S` command): `A`, `B` and the residual `R` from the forces, their derivatives, the mass, inertia and apparent mass; `APPMAT` (`SC`): Etkin's decoupled approximation | `ravl_dyn::sysmat::NSYS`, `ravl_dyn::sysmat::SysInputs`, `ravl_dyn::sysmat::StateSpace`, `ravl_dyn::sysmat::sysmat`, `ravl_dyn::sysmat::appmat`, `ravl_dyn::autil::Mat3`, `ravl_dyn::autil::Tensor3`, `ravl_dyn::autil::m3inv`, `ravl_dyn::autil::rateki3`, `ravl_dyn::autil::rotens3` | `crates/ravl-dyn/tests/sysmat_port.rs::sysmat_equals_avls_on_every_run_case`, `crates/ravl-dyn/tests/sysmat_port.rs::appmat_equals_avls_on_every_run_case`, `crates/ravl-dyn/tests/sysmat_port.rs::kinematic_rows_ignore_the_aerodynamics`, `crates/ravl-dyn/tests/sysmat_port.rs::extra_derivatives_act_like_total_derivatives`, `crates/ravl-dyn/tests/sysmat_port.rs::appmat_decouples_longitudinal_and_lateral` |
| Refusals | `SYSMAT` stops on a missing mass, inertia, speed or density and lists what is missing | `ravl_dyn::sysmat::Missing`, `ravl_dyn::sysmat::refusal_text` | `crates/ravl-dyn/tests/sysmat_port.rs::missing_parameters_are_listed_in_avls_order`, `crates/ravl-dyn/tests/sysmat_refusals.rs::refusals_byte_for_byte`, `crates/ravl-dyn/tests/sysmat_refusals.rs::a_refused_case_prints_the_previous_matrices` |
| Matrix text | `SYSSHO`: the `S` and `SC` listings of `A` and `B` | `ravl_dyn::listing::sys_text` | `crates/ravl-dyn/tests/sys_text.rs::every_s_and_sc_text_byte_for_byte`, `crates/ravl-dyn/tests/sys_text.rs::sign_changes_and_long_names` |
| Eigenvalues | `EIGSOL` with EISPACK's `RG`, dropping eigenvalues below `ETOL` (RAVL uses `faer`'s eigensolver) | `ravl_dyn::eigen::eigenvalues`, `ravl_dyn::eigen::Eigenvalue`, `ravl_dyn::eigen::EigenError`, `ravl_dyn::eigen::ETOL` | `crates/ravl-dyn/tests/eigen_port.rs::eigenvalues_match_avls_eig_files`, `crates/ravl-dyn/tests/eigen_props.rs::a_similarity_transform_keeps_them`, `crates/ravl-dyn/tests/eigen_props.rs::scaling_scales_them`, `crates/ravl-dyn/tests/eigen_props.rs::all_of_them_sum_to_the_trace`, `crates/ravl-dyn/tests/eigen_props.rs::random_matrices_pairs_trace_determinant`, `crates/ravl-dyn/tests/eigen_props.rs::random_matrices_similarity`, `crates/ravl-dyn/tests/eigen_props.rs::a_dropped_pair_member_fails` |
| Eigenvectors | `EIGSOL`'s `EVEC` (RAVL scales each to unit length) | `ravl_dyn::eigen::eigenmodes`, `ravl_dyn::eigen::Mode`, `ravl_dyn::eigen::Complex` | `crates/ravl-dyn/tests/eigen_vectors.rs::eigenvectors_of_every_sample_run_case`, `crates/ravl-dyn/tests/eigen_vectors.rs::residual_catches_a_wrong_vector` |
| Mode listing | `EIGLST`: each mode's eigenvalue and vector as MODE prints them | `ravl_dyn::listing::mode_list` | `crates/ravl-dyn/tests/mode_list.rs::avls_numbers_reprint_byte_for_byte`, `crates/ravl-dyn/tests/mode_list.rs::ravls_vectors_equal_avls_up_to_scale` |
| Eigenvalue files | `EIGOUT` (`W`) writes them, `EIGINP` (`D`) reads a file back to overlay it | `ravl_dyn::eigen::eig_file`, `ravl_dyn::eigen::read_eig_file`, `ravl_dyn::eigen::EigData`, `ravl_dyn::eigen::EigFileError`, `ravl_dyn::eigen::NRMAX`, `ravl_dyn::eigen::pair_with_data`, `ravl_dyn::eigen::Pairing` | `crates/ravl-dyn/tests/eig_file.rs::every_eig_file_is_written_byte_for_byte`, `crates/ravl-dyn/tests/eig_file.rs::header_only_and_title_cut_at_80_characters`, `crates/ravl-dyn/tests/eig_file.rs::number_formats_of_g18_8`, `crates/ravl-dyn/tests/eig_reader.rs::every_probe_file_reads_as_avl_reads_it`, `crates/ravl-dyn/tests/eig_reader.rs::sample_files_round_trip`, `crates/ravl-dyn/tests/eig_compare.rs::own_data_pairs_every_value_closely`, `crates/ravl-dyn/tests/eig_compare.rs::other_data_pairs_by_nearest_value_and_reports_leftovers` |
| Mode names | Not in AVL: short period, phugoid, Dutch roll, roll and spiral, with frequency, damping ratio, period and time to half or double | `ravl_dyn::names::ModeName`, `ravl_dyn::names::ModeInfo`, `ravl_dyn::names::mode_info`, `ravl_dyn::names::mode_infos`, and their shapes for display: `ravl_dyn::names::mode_shape`, `ravl_dyn::names::ModeShape`, `ravl_dyn::names::shape_scale`; the table for people `ravl_dyn::listing::mode_summary` | `crates/ravl-dyn/tests/mode_names.rs::every_level_run_case_has_the_five_classical_modes`, `crates/ravl-dyn/tests/mode_names.rs::names_of_plane_b737_and_supra`, `crates/ravl-dyn/tests/mode_names.rs::frequencies_damping_and_time_scales`, `crates/ravl-dyn/tests/mode_shapes.rs::shapes_equal_avls_within_its_printed_digits`, `crates/ravl-dyn/tests/mode_shapes.rs::references_follow_the_mode_names`, `crates/ravl-dyn/tests/mode_shapes.rs::shapes_ignore_the_vectors_scale`, `crates/ravl-dyn/tests/mode_summary.rs::snapshots_and_printed_numbers`, `crates/ravl-dyn/tests/mode_summary.rs::real_and_complex_modes_line_up` |
| Handling qualities | Not in AVL: MIL-F-8785C levels of each named mode for a flight-phase category and aircraft class | `ravl_dyn::hq::Category`, `ravl_dyn::hq::AircraftClass`, `ravl_dyn::hq::Level`, `ravl_dyn::hq::short_period_level`, `ravl_dyn::hq::phugoid_level`, `ravl_dyn::hq::dutch_roll_level`, `ravl_dyn::hq::roll_level`, `ravl_dyn::hq::spiral_level`, `ravl_dyn::hq::mode_level` | `crates/ravl-dyn/tests/handling_levels.rs::short_period_limits`, `crates/ravl-dyn/tests/handling_levels.rs::phugoid_limits`, `crates/ravl-dyn/tests/handling_levels.rs::dutch_roll_limits`, `crates/ravl-dyn/tests/handling_levels.rs::roll_limits`, `crates/ravl-dyn/tests/handling_levels.rs::spiral_limits`, `crates/ravl-dyn/tests/handling_levels.rs::sample_ratings_snapshot` |
| Left eigenvectors | Not in AVL: `w^H A = lambda w^H`, scaled so `w^H v = 1`, and each state's participation in each mode | `ravl_dyn::eigen::left_modes`, `ravl_dyn::eigen::LeftMode` | `crates/ravl-dyn/tests/left_modes.rs::left_eigenvectors_of_every_sample_run_case`, `crates/ravl-dyn/tests/left_modes.rs::a_diagonal_system_has_unit_participation_on_its_own_state`, `crates/ravl-dyn/tests/left_modes.rs::a_rotation_pair_has_conjugate_left_vectors`, `crates/ravl-dyn/tests/left_modes.rs::random_matrices_left_vectors` |
| Sensitivities | Not in AVL: the first-order change `w^H dA v` of an eigenvalue when a stability derivative moves | `ravl_dyn::eigen::eigenvalue_change`, and for all 36 force and moment derivatives `ravl_dyn::eigen::sensitivity_table`, `ravl_dyn::eigen::Derivative` | `crates/ravl-dyn/tests/mode_sensitivity.rs::eigenvalue_change_equals_central_differences`, `crates/ravl-dyn/tests/mode_sensitivity.rs::exact_changes_of_similar_diagonal_families`, `crates/ravl-dyn/tests/sensitivity_table.rs::entries_equal_single_derivative_changes`, `crates/ravl-dyn/tests/sensitivity_table.rs::names_and_order`, `crates/ravl-dyn/tests/sensitivity_table.rs::plane_table_snapshot` |
| Root locus | Not in AVL: the eigenvalues over a sweep of one run-case parameter, each mode followed from row to row | `ravl_dyn::locus::root_locus`, `ravl_dyn::locus::level_speed_locus` (speed and density together, lift equal to weight), `ravl_dyn::locus::level_density`, `ravl_dyn::locus::mass_locus` (mass and inertias together), `ravl_dyn::locus::LocusRow`, `ravl_dyn::locus::LocusError`, `ravl_dyn::locus::locus_table` | `crates/ravl-dyn/tests/root_locus.rs::one_point_sweeps_equal_eigenvalues_bit_for_bit`, `crates/ravl-dyn/tests/root_locus.rs::rows_follow_the_sweep_and_hold_their_eigenvalues`, `crates/ravl-dyn/tests/root_locus.rs::plane_modes_are_followed_without_swaps`, `crates/ravl-dyn/tests/root_locus.rs::a_refused_row_stops_the_sweep`, `crates/ravl-dyn/tests/root_locus.rs::plane_velocity_table_snapshot`, `crates/ravl-dyn/tests/level_speed_locus.rs::plane_in_level_flight_over_ten_speeds`, `crates/ravl-dyn/tests/level_speed_locus.rs::no_lift_is_refused`, `crates/ravl-dyn/tests/mass_locus.rs::rows_are_the_scaled_systems_on_every_sample`, `crates/ravl-dyn/tests/mass_locus.rs::plane_keeps_its_phugoid_and_spiral`, `crates/ravl-dyn/tests/mass_locus.rs::a_zero_mass_is_refused` |
| Time responses | Not in AVL (MODE only animates the modes): step, doublet, free and sampled (zero-order hold) responses from the matrix exponential | `ravl_dyn::response::expm`, `ravl_dyn::response::step_response`, `ravl_dyn::response::doublet_response`, `ravl_dyn::response::initial_response`, `ravl_dyn::response::discretize`, `ravl_dyn::response::sampled_response`, `ravl_dyn::response::gust_inputs`, `ravl_dyn::response::gust_response` (the air moving: the force and moment rows see the relative velocity), and as CSV for plotting `ravl_dyn::response::response_csv`, `ravl_dyn::response::read_response_csv`, `ravl_dyn::response::CSV_HEADER`, `ravl_dyn::response::CsvError` | `crates/ravl-dyn/tests/step_response.rs::first_order_lag`, `crates/ravl-dyn/tests/step_response.rs::undamped_oscillator`, `crates/ravl-dyn/tests/step_response.rs::pure_integrator_and_zero_time`, `crates/ravl-dyn/tests/step_response.rs::expm_closed_forms`, `crates/ravl-dyn/tests/step_response.rs::semigroup_on_every_sample_system`, `crates/ravl-dyn/tests/step_response.rs::expm_inverse_and_square`, `crates/ravl-dyn/tests/doublet_response.rs::first_order_lag_doublet_and_release`, `crates/ravl-dyn/tests/doublet_response.rs::superposition_on_every_sample_system`, `crates/ravl-dyn/tests/sampled_response.rs::held_step_and_doublet_on_every_sample_system`, `crates/ravl-dyn/tests/sampled_response.rs::first_order_lag_samples`, `crates/ravl-dyn/tests/response_check.rs::plane_responses_agree_three_ways`, `crates/ravl-dyn/tests/gust_response.rs::gust_columns_and_the_relative_wind_identity`, `crates/ravl-dyn/tests/response_csv.rs::header_follows_avls_state_order`, `crates/ravl-dyn/tests/response_csv.rs::plane_step_response_round_trips`, `crates/ravl-dyn/tests/response_csv.rs::broken_files_name_the_place`, `crates/ravl-dyn/tests/response_csv.rs::any_numbers_round_trip` |
| Frequency responses | Not in AVL: `(i w I - A)^-1 B` per state and control | `ravl_dyn::response::frequency_response`, and Bode tables `ravl_dyn::response::bode`, `ravl_dyn::response::BodePoint`, `ravl_dyn::response::log_frequencies` | `crates/ravl-dyn/tests/frequency_response.rs::first_order_lag`, `crates/ravl-dyn/tests/frequency_response.rs::residual_and_modal_sum_on_every_sample_system`, `crates/ravl-dyn/tests/frequency_response.rs::static_gain_of_nonsingular_matrices`, `crates/ravl-dyn/tests/bode.rs::first_order_lag_corner`, `crates/ravl-dyn/tests/bode.rs::log_spacing`, `crates/ravl-dyn/tests/bode.rs::every_sample_pair_is_unwrapped` |

The trimmed state that `SysInputs` needs comes from `crates/ravl-aero` (see `docs/trim.md`); `crates/ravl-aero/tests/modes_end_to_end.rs` runs the whole chain from the `.avl`, `.mass` and `.run` files to AVL's matrices and eigenvalues.

## JSON

With the `serde` feature (on by default) the results serialize with snake_case keys: eigenvalues, modes, left modes, derivatives, mode names (`"dutch_roll"`), infos, shapes, locus rows, Bode points and the handling-qualities enums (`"B"`, `"II-L"`, `"worse"`). `crates/ravl-dyn/tests/dyn_json.rs::every_sample_round_trips`, `crates/ravl-dyn/tests/dyn_json.rs::plane_locus_and_bode_round_trip` and `crates/ravl-dyn/tests/dyn_json.rs::keys_and_words` pin them.

## Example

A pitch oscillator (states `w` and `q` only, every other state at rest): its two modes, their names and time scales, and the response to a one-second elevator doublet.

```rust
use ravl_dyn::eigen::{eigenmodes, left_modes};
use ravl_dyn::names::mode_infos;
use ravl_dyn::response::doublet_response;
use ravl_dyn::sysmat::{NSYS, je};

let mut a = [[0.0; NSYS]; NSYS];
a[je::W][je::W] = -1.2;
a[je::W][je::Q] = 50.0;
a[je::Q][je::W] = -0.08;
a[je::Q][je::Q] = -1.5;
let mut b = vec![vec![0.0]; NSYS];
b[je::Q] = vec![-6.0];

// Two complex modes: a damped oscillation.
let modes = eigenmodes(&a, 50.0, 10.0, 1.0).unwrap();
assert_eq!(modes.len(), 2);
assert!(modes.iter().all(|m| m.value.re < 0.0 && m.value.im != 0.0));
let info = &mode_infos(&modes, 50.0)[0];
assert!(info.damping_ratio > 0.0 && info.damping_ratio < 1.0);

// Every participation factor list adds up to one.
for l in left_modes(&a, &modes).unwrap() {
    let sum: f64 = l.participation.iter().map(|p| p.re).sum();
    assert!((sum - 1.0).abs() < 1e-12);
}

// A doublet of half period 0.5 s: the pitch rate settles back to zero.
let x = doublet_response(&a, &b, &[0.02], 0.5, &[0.25, 20.0]);
assert!(x[0][je::Q] < 0.0);
assert!(x[1][je::Q].abs() < 1e-6);
```
