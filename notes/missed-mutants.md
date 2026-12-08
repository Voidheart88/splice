# Missed Mutants (cargo-mutants run 2026-12-07/08)

- cargo-mutants 27.1.0
- Start: 2026-12-07T21:03:38.061098965Z
- End:   2026-12-08T02:29:39.300436684Z
- Total mutants: 3392
- Caught: 1788
- **Missed: 862**
- Unviable: 740
- Timeout: 2

## Missed by file

| File | Missed |
|---|---|
| `src/frontends/kicad.rs` | 92 |
| `src/backends/plot.rs` | 71 |
| `src/sim/ac.rs` | 65 |
| `src/bench_prelude.rs` | 59 |
| `src/sim/autotune.rs` | 41 |
| `src/models/mosfet/mos0.rs` | 40 |
| `src/models/coupled_inductors/mod.rs` | 38 |
| `src/solver/rsparse.rs` | 37 |
| `src/sim/newton_armijo.rs` | 36 |
| `src/models/diode/mod.rs` | 35 |
| `src/sim/mod.rs` | 30 |
| `src/models/capacitor/mod.rs` | 29 |
| `src/models/bjt/bjt0.rs` | 28 |
| `src/models/mod.rs` | 26 |
| `src/models/isource_pulse/mod.rs` | 20 |
| `src/models/inductor/mod.rs` | 18 |
| `src/sim/newton_profiling.rs` | 15 |
| `src/frontends/spice.rs` | 14 |
| `src/solver/faer_sparse.rs` | 14 |
| `src/api.rs` | 12 |
| `src/solver/nalgebra.rs` | 12 |
| `src/solver/selector.rs` | 11 |
| `src/frontends/frontend_utils.rs` | 9 |
| `src/models/isource_sine/mod.rs` | 9 |
| `src/models/vsource_sine/mod.rs` | 9 |
| `src/frontends/serde.rs` | 8 |
| `src/models/vsource_step/mod.rs` | 6 |
| `src/backends/csv.rs` | 5 |
| `src/main.rs` | 5 |
| `src/models/gain/mod.rs` | 5 |
| `src/models/vsource_sine/spice.rs` | 5 |
| `src/backends/pipeline.rs` | 4 |
| `src/backends/raw.rs` | 4 |
| `src/frontends/spice_parser_helpers.rs` | 4 |
| `src/models/isource_step/mod.rs` | 4 |
| `src/models/spice_utils.rs` | 4 |
| `src/models/summer/spice.rs` | 4 |
| `src/models/vsource/mod.rs` | 4 |
| `src/backends/network.rs` | 3 |
| `src/models/bjt/bjt1.rs` | 3 |
| `src/network/mod.rs` | 3 |
| `src/sim/tran.rs` | 3 |
| `src/backends/html.rs` | 2 |
| `src/frontends/network.rs` | 2 |
| `src/models/controlled_sources/cccs.rs` | 2 |
| `src/models/gain/spice.rs` | 2 |
| `src/models/summer/mod.rs` | 2 |
| `src/sim/integration/bdf.rs` | 2 |
| `src/solver/faer.rs` | 2 |
| `src/models/integrator/mod.rs` | 1 |
| `src/models/isource/mod.rs` | 1 |
| `src/models/terminal_utils.rs` | 1 |
| `src/models/vsource_step/spice.rs` | 1 |

## Missed by mutation genre

| Genre | Count |
|---|---|
| BinaryOperator | 452 |
| FnValue | 268 |
| UnaryOperator | 71 |
| MatchArm | 67 |
| MatchArmGuard | 4 |

## Every missed mutant

### `src/api.rs` (12)

- [ ] L152:9 - replace Schematic::add_elements -> Result<(), SchematicError> with Ok(())
- [ ] L268:9 - replace SimOptions::dc_nested -> &mut Self with Box::leak(Box::new(Default::default()))
- [ ] L293:9 - replace SimOptions::integration_method -> &mut Self with Box::leak(Box::new(Default::default()))
- [ ] L304:9 - replace SimOptions::reltol -> &mut Self with Box::leak(Box::new(Default::default()))
- [ ] L313:9 - replace SimOptions::abstol -> &mut Self with Box::leak(Box::new(Default::default()))
- [ ] L320:9 - replace SimOptions::maxiter -> &mut Self with Box::leak(Box::new(Default::default()))
- [ ] L388:9 - replace SimResults::current -> Option<Numeric> with None
- [ ] L395:9 - replace SimResults::is_current_var -> bool with false
- [ ] L398:37 - replace || with && in SimResults::is_current_var
- [ ] L432:68 - replace == with != in SimResults::ac
- [ ] L563:8 - delete ! in simulate
- [ ] L588:47 - replace || with && in simulate

### `src/backends/csv.rs` (5)

- [ ] L22:9 - replace <impl Backend for CsvBackend>::output_data -> Result<(), BackendError> with Ok(())
- [ ] L47:9 - replace CsvBackend::output_op_data -> Result<(), BackendError> with Ok(())
- [ ] L66:9 - replace CsvBackend::output_dc_data -> Result<(), BackendError> with Ok(())
- [ ] L117:9 - replace CsvBackend::output_ac_data -> Result<(), BackendError> with Ok(())
- [ ] L147:9 - replace CsvBackend::output_tran_data -> Result<(), BackendError> with Ok(())

### `src/backends/html.rs` (2)

- [ ] L33:9 - replace <impl Backend for HtmlBackend>::output_data -> Result<(), BackendError> with Ok(())
- [ ] L62:9 - replace HtmlBackend::generate_html -> Result<(), BackendError> with Ok(())

### `src/backends/network.rs` (3)

- [ ] L34:9 - replace <impl Backend for NetworkBackend>::output_data -> Result<(), BackendError> with Ok(())
- [ ] L50:9 - replace NetworkBackend::build_network_variables -> Vec<NetworkVariable> with vec![]
- [ ] L80:5 - replace msgpack_write -> Result<(), BackendError> with Ok(())

### `src/backends/pipeline.rs` (4)

- [ ] L298:5 - replace format_variable -> String with String::new()
- [ ] L298:5 - replace format_variable -> String with "xyzzy".into()
- [ ] L303:5 - replace unit_to_string -> String with String::new()
- [ ] L303:5 - replace unit_to_string -> String with "xyzzy".into()

### `src/backends/plot.rs` (71)

- [ ] L74:9 - replace PlotBackend::plot_op_data -> Result<(), BackendError> with Ok(())
- [ ] L74:33 - replace || with && in PlotBackend::plot_op_data
- [ ] L124:33 - replace || with && in PlotBackend::plot_dc_data
- [ ] L143:13 - delete match arm (Some(second), Some(_)) in PlotBackend::plot_dc_data
- [ ] L197:33 - replace || with && in PlotBackend::plot_ac_data
- [ ] L233:22 - delete - in PlotBackend::plot_ac_data
- [ ] L273:33 - replace || with && in PlotBackend::plot_tran_data
- [ ] L326:9 - replace PlotBackend::series_color -> RGBColor with Default::default()
- [ ] L326:23 - replace % with / in PlotBackend::series_color
- [ ] L326:23 - replace % with + in PlotBackend::series_color
- [ ] L327:13 - delete match arm 0 in PlotBackend::series_color
- [ ] L328:13 - delete match arm 1 in PlotBackend::series_color
- [ ] L329:13 - delete match arm 2 in PlotBackend::series_color
- [ ] L330:13 - delete match arm 3 in PlotBackend::series_color
- [ ] L337:9 - replace PlotBackend::op_color -> RGBColor with Default::default()
- [ ] L337:38 - replace || with && in PlotBackend::op_color
- [ ] L337:50 - replace == with != in PlotBackend::op_color
- [ ] L346:9 - replace PlotBackend::db_scale -> f64 with 0.0
- [ ] L346:9 - replace PlotBackend::db_scale -> f64 with 1.0
- [ ] L346:9 - replace PlotBackend::db_scale -> f64 with -1.0
- [ ] L346:18 - replace > with == in PlotBackend::db_scale
- [ ] L346:18 - replace > with < in PlotBackend::db_scale
- [ ] L346:18 - replace > with >= in PlotBackend::db_scale
- [ ] L347:18 - replace * with + in PlotBackend::db_scale
- [ ] L347:18 - replace * with / in PlotBackend::db_scale
- [ ] L349:13 - delete - in PlotBackend::db_scale
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(0.0, 0.0)]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(0.0, 1.0)]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(0.0, -1.0)]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(1.0, 0.0)]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(1.0, 1.0)]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(1.0, -1.0)]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(-1.0, 0.0)]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(-1.0, 1.0)]
- [ ] L355:9 - replace PlotBackend::dc_points -> Vec<(f64, f64)> with vec![(-1.0, -1.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(0.0, 0.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(0.0, 1.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(0.0, -1.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(1.0, 0.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(1.0, 1.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(1.0, -1.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(-1.0, 0.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(-1.0, 1.0)]
- [ ] L364:9 - replace PlotBackend::ac_points -> Vec<(f64, f64)> with vec![(-1.0, -1.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(0.0, 0.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(0.0, 1.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(0.0, -1.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(1.0, 0.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(1.0, 1.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(1.0, -1.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(-1.0, 0.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(-1.0, 1.0)]
- [ ] L373:9 - replace PlotBackend::tran_points -> Vec<(f64, f64)> with vec![(-1.0, -1.0)]
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (0.0, 0.0)
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (0.0, 1.0)
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (0.0, -1.0)
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (1.0, 0.0)
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (1.0, 1.0)
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (1.0, -1.0)
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (-1.0, 0.0)
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (-1.0, 1.0)
- [ ] L382:9 - replace PlotBackend::find_min_max -> (f64, f64) with (-1.0, -1.0)
- [ ] L389:9 - replace PlotBackend::get_max_value -> f64 with 0.0
- [ ] L389:9 - replace PlotBackend::get_max_value -> f64 with 1.0
- [ ] L389:9 - replace PlotBackend::get_max_value -> f64 with -1.0
- [ ] L398:9 - replace PlotBackend::get_max_value_for_all_vars -> f64 with 0.0
- [ ] L398:9 - replace PlotBackend::get_max_value_for_all_vars -> f64 with 1.0
- [ ] L398:9 - replace PlotBackend::get_max_value_for_all_vars -> f64 with -1.0

### `src/backends/raw.rs` (4)

- [ ] L102:5 - replace write_numerics with ()
- [ ] L183:9 - replace RawBackend::write_variables -> Result<(), BackendError> with Ok(())
- [ ] L206:9 - replace RawBackend::write_metadata -> Result<(), BackendError> with Ok(())
- [ ] L239:9 - replace RawBackend::write_data -> Result<(), BackendError> with Ok(())

### `src/bench_prelude.rs` (59)

- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![], vec![], vec![])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![], vec![], vec![Default::default()])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![], vec![Default::default()], vec![])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![], vec![Default::default()], vec![Default::default()])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![vec![]], vec![], vec![])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![vec![]], vec![], vec![Default::default()])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![vec![]], vec![Default::default()], vec![])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![vec![]], vec![Default::default()], vec![Default::default()])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![vec![Default::default()]], vec![], vec![])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![vec![Default::default()]], vec![], vec![Default::default()])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![vec![Default::default()]], vec![Default::default()], vec![])
- [ ] L40:5 - replace generate_solvable_system -> (Vec<Vec<Numeric>>, Vec<Numeric>, Vec<Numeric>) with (vec![vec![Default::default()]], vec![Default::default()], vec![Default::default()])
- [ ] L45:28 - replace == with != in generate_solvable_system
- [ ] L47:47 - replace < with == in generate_solvable_system
- [ ] L47:47 - replace < with > in generate_solvable_system
- [ ] L47:47 - replace < with <= in generate_solvable_system
- [ ] L48:34 - delete - in generate_solvable_system
- [ ] L66:35 - delete - in generate_solvable_system
- [ ] L83:5 - replace dot_row -> Numeric with Default::default()
- [ ] L90:5 - replace push_resistor with ()
- [ ] L106:5 - replace expand_row -> (Vec<SerdeElement>, usize) with (vec![], 0)
- [ ] L106:5 - replace expand_row -> (Vec<SerdeElement>, usize) with (vec![], 1)
- [ ] L106:5 - replace expand_row -> (Vec<SerdeElement>, usize) with (vec![Default::default()], 0)
- [ ] L106:5 - replace expand_row -> (Vec<SerdeElement>, usize) with (vec![Default::default()], 1)
- [ ] L109:39 - replace == with != in expand_row
- [ ] L109:44 - replace && with || in expand_row
- [ ] L109:51 - replace == with != in expand_row
- [ ] L112:30 - replace - with + in expand_row
- [ ] L112:30 - replace - with / in expand_row
- [ ] L114:36 - replace == with != in expand_row
- [ ] L114:44 - replace - with + in expand_row
- [ ] L114:44 - replace - with / in expand_row
- [ ] L116:26 - replace != with == in expand_row
- [ ] L119:30 - replace += with -= in expand_row
- [ ] L119:30 - replace += with *= in expand_row
- [ ] L125:12 - replace < with == in expand_row
- [ ] L125:12 - replace < with > in expand_row
- [ ] L125:12 - replace < with <= in expand_row
- [ ] L125:19 - replace - with + in expand_row
- [ ] L125:19 - replace - with / in expand_row
- [ ] L126:33 - replace == with != in expand_row
- [ ] L126:64 - replace - with + in expand_row
- [ ] L126:64 - replace - with / in expand_row
- [ ] L145:5 - replace create_simple_rc_circuit -> SerdeCircuit with Default::default()
- [ ] L185:5 - replace create_medium_circuit -> SerdeCircuit with Default::default()
- [ ] L197:30 - replace == with != in create_medium_circuit
- [ ] L244:5 - replace create_large_circuit -> SerdeCircuit with Default::default()
- [ ] L289:5 - replace generate_rc_step_circuit -> String with String::new()
- [ ] L289:5 - replace generate_rc_step_circuit -> String with "xyzzy".into()
- [ ] L311:5 - replace rc_analytical_solution_golden -> Numeric with Default::default()
- [ ] L311:17 - replace * with + in rc_analytical_solution_golden
- [ ] L311:17 - replace * with / in rc_analytical_solution_golden
- [ ] L312:13 - replace * with + in rc_analytical_solution_golden
- [ ] L312:13 - replace * with / in rc_analytical_solution_golden
- [ ] L312:31 - replace - with + in rc_analytical_solution_golden
- [ ] L312:31 - replace - with / in rc_analytical_solution_golden
- [ ] L312:34 - delete - in rc_analytical_solution_golden
- [ ] L312:37 - replace / with % in rc_analytical_solution_golden
- [ ] L312:37 - replace / with * in rc_analytical_solution_golden

### `src/frontends/frontend_utils.rs` (9)

- [ ] L86:9 - replace VariableBuilder::get_or_create -> Option<Variable> with None
- [ ] L86:17 - replace == with != in VariableBuilder::get_or_create
- [ ] L101:25 - replace += with -= in VariableBuilder::get_or_create
- [ ] L101:25 - replace += with *= in VariableBuilder::get_or_create
- [ ] L119:9 - replace VariableBuilder::get_pair -> (Option<Variable>, Option<Variable>) with (None, None)
- [ ] L134:9 - replace VariableBuilder::get_triple -> (Option<Variable>, Option<Variable>, Option<Variable>) with (None, None, None)
- [ ] L153:9 - replace VariableBuilder::get_quad -> (Option<Variable>, Option<Variable>, Option<Variable>, Option<Variable>,) with (None, None, None, None)
- [ ] L162:9 - replace VariableBuilder::next_index -> usize with 0
- [ ] L162:9 - replace VariableBuilder::next_index -> usize with 1

### `src/frontends/kicad.rs` (92)

- [ ] L183:46 - replace == with != in KicadFrontend::parse_schematic
- [ ] L187:46 - replace == with != in KicadFrontend::parse_schematic
- [ ] L191:46 - replace == with != in KicadFrontend::parse_schematic
- [ ] L195:46 - replace == with != in KicadFrontend::parse_schematic
- [ ] L199:46 - replace == with != in KicadFrontend::parse_schematic
- [ ] L203:46 - replace == with != in KicadFrontend::parse_schematic
- [ ] L277:24 - replace < with > in KicadFrontend::key_value
- [ ] L297:9 - replace KicadFrontend::extract_pin -> Option<(String, String)> with None
- [ ] L297:9 - replace KicadFrontend::extract_pin -> Option<(String, String)> with Some((String::new(), String::new()))
- [ ] L297:9 - replace KicadFrontend::extract_pin -> Option<(String, String)> with Some((String::new(), "xyzzy".into()))
- [ ] L297:9 - replace KicadFrontend::extract_pin -> Option<(String, String)> with Some(("xyzzy".into(), String::new()))
- [ ] L297:9 - replace KicadFrontend::extract_pin -> Option<(String, String)> with Some(("xyzzy".into(), "xyzzy".into()))
- [ ] L306:9 - replace KicadFrontend::extract_pins -> HashMap<String, String> with HashMap::new()
- [ ] L306:9 - replace KicadFrontend::extract_pins -> HashMap<String, String> with HashMap::from_iter([(String::new(), String::new())])
- [ ] L306:9 - replace KicadFrontend::extract_pins -> HashMap<String, String> with HashMap::from_iter([(String::new(), "xyzzy".into())])
- [ ] L306:9 - replace KicadFrontend::extract_pins -> HashMap<String, String> with HashMap::from_iter([("xyzzy".into(), String::new())])
- [ ] L306:9 - replace KicadFrontend::extract_pins -> HashMap<String, String> with HashMap::from_iter([("xyzzy".into(), "xyzzy".into())])
- [ ] L308:45 - replace == with != in KicadFrontend::extract_pins
- [ ] L375:43 - replace == with != in KicadFrontend::parse_global_label
- [ ] L381:43 - replace == with != in KicadFrontend::parse_global_label
- [ ] L397:43 - replace == with != in KicadFrontend::parse_hierarchical_label
- [ ] L403:43 - replace == with != in KicadFrontend::parse_hierarchical_label
- [ ] L419:30 - replace == with != in KicadFrontend::parse_sheet
- [ ] L425:30 - replace == with != in KicadFrontend::parse_sheet
- [ ] L440:9 - replace KicadFrontend::parse_sheet_pin -> Option<KicadSheetPin> with None
- [ ] L441:28 - replace < with == in KicadFrontend::parse_sheet_pin
- [ ] L441:28 - replace < with > in KicadFrontend::parse_sheet_pin
- [ ] L441:28 - replace < with <= in KicadFrontend::parse_sheet_pin
- [ ] L455:9 - replace KicadFrontend::parse_spice_directive -> Result<(String, Option<SimulationCommand>), FrontendError> with Ok((String::new(), None))
- [ ] L455:9 - replace KicadFrontend::parse_spice_directive -> Result<(String, Option<SimulationCommand>), FrontendError> with Ok(("xyzzy".into(), None))
- [ ] L474:43 - replace == with != in KicadFrontend::parse_power_flag
- [ ] L487:9 - replace KicadFrontend::find_string_child -> Option<String> with None
- [ ] L487:9 - replace KicadFrontend::find_string_child -> Option<String> with Some(String::new())
- [ ] L487:9 - replace KicadFrontend::find_string_child -> Option<String> with Some("xyzzy".into())
- [ ] L490:43 - replace == with != in KicadFrontend::find_string_child
- [ ] L495:9 - replace KicadFrontend::parse_coords -> Option<(Numeric, Numeric)> with None
- [ ] L495:9 - replace KicadFrontend::parse_coords -> Option<(Numeric, Numeric)> with Some((Default::default(), Default::default()))
- [ ] L496:25 - replace < with == in KicadFrontend::parse_coords
- [ ] L496:25 - replace < with > in KicadFrontend::parse_coords
- [ ] L496:25 - replace < with <= in KicadFrontend::parse_coords
- [ ] L509:9 - replace KicadFrontend::parse_no_connect -> Result<Option<KicadNoConnect>, FrontendError> with Ok(None)
- [ ] L514:45 - replace == with != in KicadFrontend::parse_no_connect
- [ ] L521:9 - replace KicadFrontend::parse_no_connect_pin -> Option<(String, String)> with None
- [ ] L521:9 - replace KicadFrontend::parse_no_connect_pin -> Option<(String, String)> with Some((String::new(), String::new()))
- [ ] L521:9 - replace KicadFrontend::parse_no_connect_pin -> Option<(String, String)> with Some((String::new(), "xyzzy".into()))
- [ ] L521:9 - replace KicadFrontend::parse_no_connect_pin -> Option<(String, String)> with Some(("xyzzy".into(), String::new()))
- [ ] L521:9 - replace KicadFrontend::parse_no_connect_pin -> Option<(String, String)> with Some(("xyzzy".into(), "xyzzy".into()))
- [ ] L534:13 - delete match arm ".op" in KicadFrontend::parse_spice_command
- [ ] L535:13 - delete match arm ".tran" in KicadFrontend::parse_spice_command
- [ ] L536:13 - delete match arm ".dc" in KicadFrontend::parse_spice_command
- [ ] L537:13 - delete match arm ".ac" in KicadFrontend::parse_spice_command
- [ ] L547:24 - replace < with == in KicadFrontend::parse_tran_command
- [ ] L547:24 - replace < with > in KicadFrontend::parse_tran_command
- [ ] L547:24 - replace < with <= in KicadFrontend::parse_tran_command
- [ ] L559:24 - replace < with == in KicadFrontend::parse_dc_command
- [ ] L559:24 - replace < with > in KicadFrontend::parse_dc_command
- [ ] L559:24 - replace < with <= in KicadFrontend::parse_dc_command
- [ ] L573:24 - replace < with == in KicadFrontend::parse_ac_command
- [ ] L573:24 - replace < with > in KicadFrontend::parse_ac_command
- [ ] L573:24 - replace < with <= in KicadFrontend::parse_ac_command
- [ ] L579:13 - delete match arm "dec" in KicadFrontend::parse_ac_command
- [ ] L580:13 - delete match arm "oct" in KicadFrontend::parse_ac_command
- [ ] L621:9 - replace KicadFrontend::log_sheet with ()
- [ ] L636:9 - replace KicadFrontend::log_hierarchical_label with ()
- [ ] L646:32 - replace == with != in KicadFrontend::net_entries
- [ ] L657:9 - replace KicadFrontend::component_entries -> Vec<(String, String)> with vec![]
- [ ] L657:9 - replace KicadFrontend::component_entries -> Vec<(String, String)> with vec![(String::new(), String::new())]
- [ ] L657:9 - replace KicadFrontend::component_entries -> Vec<(String, String)> with vec![(String::new(), "xyzzy".into())]
- [ ] L657:9 - replace KicadFrontend::component_entries -> Vec<(String, String)> with vec![("xyzzy".into(), String::new())]
- [ ] L657:9 - replace KicadFrontend::component_entries -> Vec<(String, String)> with vec![("xyzzy".into(), "xyzzy".into())]
- [ ] L666:9 - replace KicadFrontend::power_flag_entry -> Option<(String, String)> with None
- [ ] L666:9 - replace KicadFrontend::power_flag_entry -> Option<(String, String)> with Some((String::new(), String::new()))
- [ ] L666:9 - replace KicadFrontend::power_flag_entry -> Option<(String, String)> with Some((String::new(), "xyzzy".into()))
- [ ] L666:9 - replace KicadFrontend::power_flag_entry -> Option<(String, String)> with Some(("xyzzy".into(), String::new()))
- [ ] L666:9 - replace KicadFrontend::power_flag_entry -> Option<(String, String)> with Some(("xyzzy".into(), "xyzzy".into()))
- [ ] L714:9 - replace KicadFrontend::parse_bjt_model -> Bjt0Options with Default::default()
- [ ] L729:9 - replace KicadFrontend::parse_mosfet_model -> crate::models::mosfet::Mos0Options with Default::default()
- [ ] L739:9 - replace KicadFrontend::parse_param -> Option<(String, Numeric)> with None
- [ ] L739:9 - replace KicadFrontend::parse_param -> Option<(String, Numeric)> with Some((String::new(), Default::default()))
- [ ] L739:9 - replace KicadFrontend::parse_param -> Option<(String, Numeric)> with Some(("xyzzy".into(), Default::default()))
- [ ] L740:24 - replace != with == in KicadFrontend::parse_param
- [ ] L751:9 - replace KicadFrontend::parse_model_params -> Option<Vec<(String, Numeric)>> with None
- [ ] L751:9 - replace KicadFrontend::parse_model_params -> Option<Vec<(String, Numeric)>> with Some(vec![])
- [ ] L751:9 - replace KicadFrontend::parse_model_params -> Option<Vec<(String, Numeric)>> with Some(vec![(String::new(), Default::default())])
- [ ] L751:9 - replace KicadFrontend::parse_model_params -> Option<Vec<(String, Numeric)>> with Some(vec![("xyzzy".into(), Default::default())])
- [ ] L751:12 - delete ! in KicadFrontend::parse_model_params
- [ ] L781:9 - replace KicadFrontend::is_no_connect -> bool with false
- [ ] L836:13 - delete match arm '#' in KicadFrontend::process_component
- [ ] L859:13 - replace && with || in KicadFrontend::process_resistor
- [ ] L901:13 - replace && with || in KicadFrontend::process_capacitor
- [ ] L943:13 - replace && with || in KicadFrontend::process_inductor
- [ ] L1301:27 - delete ! in <impl Frontend for KicadFrontend>::simulation

### `src/frontends/network.rs` (2)

- [ ] L87:9 - replace NetworkFrontend::get_port -> u16 with 0
- [ ] L87:9 - replace NetworkFrontend::get_port -> u16 with 1

### `src/frontends/serde.rs` (8)

- [ ] L134:9 - replace SerdeDC::source -> &str with ""
- [ ] L134:9 - replace SerdeDC::source -> &str with "xyzzy"
- [ ] L179:9 - replace SerdeAC::fstep -> usize with 0
- [ ] L179:9 - replace SerdeAC::fstep -> usize with 1
- [ ] L341:17 - delete match arm "be" | "backward_euler" in <impl From<SerdeOption> for SimulationOption>::from
- [ ] L342:17 - delete match arm "forward_euler" in <impl From<SerdeOption> for SimulationOption>::from
- [ ] L343:17 - delete match arm "trapezoidal" | "traps" in <impl From<SerdeOption> for SimulationOption>::from
- [ ] L344:17 - delete match arm "gear" | "bdf" in <impl From<SerdeOption> for SimulationOption>::from

### `src/frontends/spice.rs` (14)

- [ ] L203:13 - delete match arm Rule::CMD_OUT in SpiceFrontend::process_command
- [ ] L204:13 - delete match arm Rule::CMD_OPTIONS in SpiceFrontend::process_command
- [ ] L428:9 - replace SpiceFrontend::process_out -> Result<(), FrontendError> with Ok(())
- [ ] L449:9 - replace SpiceFrontend::process_options -> Result<(), FrontendError> with Ok(())
- [ ] L466:9 - replace SpiceFrontend::process_option -> Result<(), FrontendError> with Ok(())
- [ ] L482:9 - replace SpiceFrontend::parse_option_value -> Result<Option<SimulationOption>, FrontendError> with Ok(None)
- [ ] L482:12 - delete ! in SpiceFrontend::parse_option_value
- [ ] L488:42 - replace + with - in SpiceFrontend::parse_option_value
- [ ] L488:42 - replace + with * in SpiceFrontend::parse_option_value
- [ ] L574:13 - delete match arm Rule::ELE_VSOURCE_SIN in SpiceFrontend::process_element
- [ ] L604:13 - delete match arm Rule::ELE_BJT in SpiceFrontend::process_element
- [ ] L607:13 - delete match arm Rule::ELE_GAIN in SpiceFrontend::process_element
- [ ] L613:13 - delete match arm Rule::ELE_VCCS in SpiceFrontend::process_element
- [ ] L616:13 - delete match arm Rule::ELE_CCCS in SpiceFrontend::process_element

### `src/frontends/spice_parser_helpers.rs` (4)

- [ ] L81:9 - replace SpiceElementParser<'a>::parse_value_or_default -> Result<Numeric, FrontendError> with Ok(Default::default())
- [ ] L110:35 - replace - with + in SpiceElementParser<'a>::parse_remaining_values
- [ ] L110:56 - replace - with + in SpiceElementParser<'a>::parse_remaining_values
- [ ] L117:9 - replace SpiceElementParser<'a>::has_more -> bool with true

### `src/main.rs` (5)

- [ ] L89:5 - replace main -> Result<()> with Ok(())
- [ ] L92:21 - replace == with != in main
- [ ] L92:43 - replace && with || in main
- [ ] L92:58 - replace == with != in main
- [ ] L115:5 - replace initialize_logging -> Result<()> with Ok(())

### `src/models/bjt/bjt0.rs` (28)

- [ ] L101:53 - replace / with % in BjtConductances::ib_derivatives
- [ ] L101:53 - replace / with * in BjtConductances::ib_derivatives
- [ ] L102:31 - replace / with % in BjtConductances::ib_derivatives
- [ ] L102:31 - replace / with * in BjtConductances::ib_derivatives
- [ ] L108:56 - replace / with * in BjtConductances::ic_derivatives
- [ ] L109:43 - replace / with * in BjtConductances::ic_derivatives
- [ ] L268:31 - replace > with >= in Bjt0Bundle::triples
- [ ] L271:20 - replace / with % in Bjt0Bundle::triples
- [ ] L271:20 - replace / with * in Bjt0Bundle::triples
- [ ] L273:31 - replace > with >= in Bjt0Bundle::triples
- [ ] L276:20 - replace / with % in Bjt0Bundle::triples
- [ ] L276:20 - replace / with * in Bjt0Bundle::triples
- [ ] L332:69 - delete - in Bjt0Bundle::ac_triples
- [ ] L332:85 - delete - in Bjt0Bundle::ac_triples
- [ ] L336:63 - replace + with - in Bjt0Bundle::ac_triples
- [ ] L336:63 - replace + with * in Bjt0Bundle::ac_triples
- [ ] L358:36 - replace > with >= in Bjt0Bundle::pairs
- [ ] L362:34 - replace / with % in Bjt0Bundle::pairs
- [ ] L362:34 - replace / with * in Bjt0Bundle::pairs
- [ ] L364:36 - replace > with >= in Bjt0Bundle::pairs
- [ ] L366:22 - replace - with + in Bjt0Bundle::pairs
- [ ] L366:22 - replace - with / in Bjt0Bundle::pairs
- [ ] L368:34 - replace / with % in Bjt0Bundle::pairs
- [ ] L368:34 - replace / with * in Bjt0Bundle::pairs
- [ ] L389:61 - replace + with - in Bjt0Bundle::pairs
- [ ] L389:61 - replace + with * in Bjt0Bundle::pairs
- [ ] L389:74 - delete - in Bjt0Bundle::pairs
- [ ] L389:80 - replace - with + in Bjt0Bundle::pairs

### `src/models/bjt/bjt1.rs` (3)

- [ ] L64:9 - replace Bjt1Bundle::b_idx -> Option<usize> with Some(0)
- [ ] L67:9 - replace Bjt1Bundle::c_idx -> Option<usize> with Some(1)
- [ ] L73:9 - replace Bjt1Bundle::triple_idx -> Option<TripleIdx<12>> with None

### `src/models/capacitor/mod.rs` (29)

- [ ] L67:9 - replace CapacitorBundle::resolve_variables with ()
- [ ] L89:9 - replace CapacitorBundle::voltage_history -> &[Numeric] with Vec::leak(Vec::new())
- [ ] L89:9 - replace CapacitorBundle::voltage_history -> &[Numeric] with Vec::leak(vec![Default::default()])
- [ ] L100:39 - replace > with == in CapacitorBundle::update_previous_voltage
- [ ] L100:39 - replace > with < in CapacitorBundle::update_previous_voltage
- [ ] L100:39 - replace > with >= in CapacitorBundle::update_previous_voltage
- [ ] L175:61 - delete - in CapacitorBundle::compute_pairs
- [ ] L175:64 - replace * with + in CapacitorBundle::compute_pairs
- [ ] L175:64 - replace * with / in CapacitorBundle::compute_pairs
- [ ] L175:84 - replace * with + in CapacitorBundle::compute_pairs
- [ ] L175:84 - replace * with / in CapacitorBundle::compute_pairs
- [ ] L177:55 - delete - in CapacitorBundle::compute_pairs
- [ ] L177:58 - replace * with + in CapacitorBundle::compute_pairs
- [ ] L177:58 - replace * with / in CapacitorBundle::compute_pairs
- [ ] L195:9 - replace CapacitorBundle::pairs_trapezoidal -> Pairs<Numeric, 2> with Pairs::new(Default::default())
- [ ] L195:40 - replace * with / in CapacitorBundle::pairs_trapezoidal
- [ ] L195:47 - replace / with % in CapacitorBundle::pairs_trapezoidal
- [ ] L195:47 - replace / with * in CapacitorBundle::pairs_trapezoidal
- [ ] L201:50 - replace * with + in CapacitorBundle::triples_trapezoidal
- [ ] L220:36 - delete - in CapacitorBundle::triples_trapezoidal
- [ ] L221:36 - delete - in CapacitorBundle::triples_trapezoidal
- [ ] L249:61 - delete - in CapacitorBundle::pairs_bdf
- [ ] L249:64 - replace * with + in CapacitorBundle::pairs_bdf
- [ ] L249:64 - replace * with / in CapacitorBundle::pairs_bdf
- [ ] L249:84 - replace * with + in CapacitorBundle::pairs_bdf
- [ ] L249:84 - replace * with / in CapacitorBundle::pairs_bdf
- [ ] L251:55 - delete - in CapacitorBundle::pairs_bdf
- [ ] L251:58 - replace * with + in CapacitorBundle::pairs_bdf
- [ ] L251:58 - replace * with / in CapacitorBundle::pairs_bdf

### `src/models/controlled_sources/cccs.rs` (2)

- [ ] L110:9 - replace CCCSBundle::ac_triples -> Triples<ComplexNumeric, 4> with Triples::new(Default::default())
- [ ] L118:44 - delete - in CCCSBundle::ac_triples

### `src/models/coupled_inductors/mod.rs` (38)

- [ ] L115:13 - replace || with && in CoupledInductorsBundle::get_triple_indices
- [ ] L116:13 - replace || with && in CoupledInductorsBundle::get_triple_indices
- [ ] L117:13 - replace || with && in CoupledInductorsBundle::get_triple_indices
- [ ] L129:38 - replace || with && in CoupledInductorsBundle::get_triple_indices
- [ ] L130:13 - replace || with && in CoupledInductorsBundle::get_triple_indices
- [ ] L130:42 - replace || with && in CoupledInductorsBundle::get_triple_indices
- [ ] L155:13 - replace || with && in CoupledInductorsBundle::get_time_variant_triples
- [ ] L156:13 - replace || with && in CoupledInductorsBundle::get_time_variant_triples
- [ ] L157:13 - replace || with && in CoupledInductorsBundle::get_time_variant_triples
- [ ] L169:46 - replace / with % in CoupledInductorsBundle::get_time_variant_triples
- [ ] L169:46 - replace / with * in CoupledInductorsBundle::get_time_variant_triples
- [ ] L184:38 - delete - in CoupledInductorsBundle::get_time_variant_triples
- [ ] L185:38 - delete - in CoupledInductorsBundle::get_time_variant_triples
- [ ] L198:9 - replace CoupledInductorsBundle::get_pairs -> Pairs<Numeric, 2> with Pairs::new(Default::default())
- [ ] L199:13 - replace || with && in CoupledInductorsBundle::get_pairs
- [ ] L200:13 - replace || with && in CoupledInductorsBundle::get_pairs
- [ ] L201:13 - replace || with && in CoupledInductorsBundle::get_pairs
- [ ] L209:14 - replace <= with > in CoupledInductorsBundle::get_pairs
- [ ] L243:13 - replace || with && in CoupledInductorsBundle::get_ac_triples
- [ ] L244:13 - replace || with && in CoupledInductorsBundle::get_ac_triples
- [ ] L245:13 - replace || with && in CoupledInductorsBundle::get_ac_triples
- [ ] L258:17 - replace < with == in CoupledInductorsBundle::get_ac_triples
- [ ] L258:17 - replace < with <= in CoupledInductorsBundle::get_ac_triples
- [ ] L262:37 - replace + with - in CoupledInductorsBundle::get_ac_triples
- [ ] L262:37 - replace + with * in CoupledInductorsBundle::get_ac_triples
- [ ] L262:55 - replace * with + in CoupledInductorsBundle::get_ac_triples
- [ ] L262:55 - replace * with / in CoupledInductorsBundle::get_ac_triples
- [ ] L262:71 - replace * with + in CoupledInductorsBundle::get_ac_triples
- [ ] L262:71 - replace * with / in CoupledInductorsBundle::get_ac_triples
- [ ] L267:17 - delete - in CoupledInductorsBundle::get_ac_triples
- [ ] L267:33 - replace / with % in CoupledInductorsBundle::get_ac_triples
- [ ] L267:33 - replace / with * in CoupledInductorsBundle::get_ac_triples
- [ ] L267:42 - replace * with + in CoupledInductorsBundle::get_ac_triples
- [ ] L267:42 - replace * with / in CoupledInductorsBundle::get_ac_triples
- [ ] L280:38 - delete - in CoupledInductorsBundle::get_ac_triples
- [ ] L281:38 - delete - in CoupledInductorsBundle::get_ac_triples
- [ ] L289:9 - replace CoupledInductorsBundle::get_cplx_triple_indices -> Option<TripleIdx<4>> with None
- [ ] L294:9 - replace CoupledInductorsBundle::is_nonlinear -> bool with true

### `src/models/diode/mod.rs` (35)

- [ ] L44:49 - delete - in conductance_triples
- [ ] L44:61 - delete - in conductance_triples
- [ ] L58:12 - replace > with == in limited_exp
- [ ] L58:12 - replace > with >= in limited_exp
- [ ] L60:23 - replace - with + in limited_exp
- [ ] L60:23 - replace - with / in limited_exp
- [ ] L115:9 - replace DiodeBundle::clear_ac_mode with ()
- [ ] L120:9 - replace DiodeBundle::is_in_ac_mode -> bool with true
- [ ] L120:9 - replace DiodeBundle::is_in_ac_mode -> bool with false
- [ ] L139:9 - replace DiodeBundle::small_signal_conductance -> Numeric with Default::default()
- [ ] L139:16 - replace > with == in DiodeBundle::small_signal_conductance
- [ ] L139:16 - replace > with < in DiodeBundle::small_signal_conductance
- [ ] L139:16 - replace > with >= in DiodeBundle::small_signal_conductance
- [ ] L141:17 - replace / with % in DiodeBundle::small_signal_conductance
- [ ] L141:17 - replace / with * in DiodeBundle::small_signal_conductance
- [ ] L144:27 - replace / with % in DiodeBundle::small_signal_conductance
- [ ] L144:27 - replace / with * in DiodeBundle::small_signal_conductance
- [ ] L166:33 - replace - with + in DiodeBundle::triples
- [ ] L170:44 - replace - with + in DiodeBundle::triples
- [ ] L170:44 - replace - with / in DiodeBundle::triples
- [ ] L194:9 - replace DiodeBundle::triple_idx -> Option<TripleIdx<4>> with None
- [ ] L208:33 - replace - with + in DiodeBundle::pairs
- [ ] L212:44 - replace - with + in DiodeBundle::pairs
- [ ] L212:44 - replace - with / in DiodeBundle::pairs
- [ ] L217:30 - replace - with + in DiodeBundle::pairs
- [ ] L217:30 - replace - with / in DiodeBundle::pairs
- [ ] L217:54 - replace * with + in DiodeBundle::pairs
- [ ] L217:54 - replace * with / in DiodeBundle::pairs
- [ ] L221:22 - delete - in DiodeBundle::pairs
- [ ] L221:30 - replace - with + in DiodeBundle::pairs
- [ ] L221:30 - replace - with / in DiodeBundle::pairs
- [ ] L221:49 - delete - in DiodeBundle::pairs
- [ ] L221:55 - replace * with + in DiodeBundle::pairs
- [ ] L221:55 - replace * with / in DiodeBundle::pairs
- [ ] L249:9 - replace DiodeBundle::cathode -> Option<&Variable> with None

### `src/models/gain/mod.rs` (5)

- [ ] L66:9 - replace GainBundle::triple_idx -> Option<TripleIdx<4>> with None
- [ ] L67:13 - delete match arm (Some(input_idx), Some(output_idx)) in GainBundle::triple_idx
- [ ] L73:9 - replace GainBundle::ac_triples -> Triples<ComplexNumeric, 4> with Triples::new(Default::default())
- [ ] L85:21 - delete - in GainBundle::ac_triples
- [ ] L94:9 - replace GainBundle::pairs -> Pairs<Numeric, 0> with Pairs::new(Default::default())

### `src/models/gain/spice.rs` (2)

- [ ] L28:28 - replace < with == in <impl ProcessSpiceElement for GainBundle>::process
- [ ] L28:28 - replace < with <= in <impl ProcessSpiceElement for GainBundle>::process

### `src/models/inductor/mod.rs` (18)

- [ ] L69:9 - replace InductorBundle::resolve_variables with ()
- [ ] L86:9 - replace InductorBundle::set_previous_voltage with ()
- [ ] L92:9 - replace InductorBundle::current_history -> &[Numeric] with Vec::leak(Vec::new())
- [ ] L92:9 - replace InductorBundle::current_history -> &[Numeric] with Vec::leak(vec![Default::default()])
- [ ] L103:39 - replace > with == in InductorBundle::update_previous_current
- [ ] L103:39 - replace > with < in InductorBundle::update_previous_current
- [ ] L103:39 - replace > with >= in InductorBundle::update_previous_current
- [ ] L198:9 - replace InductorBundle::pairs_trapezoidal -> Pairs<Numeric, 2> with Pairs::new(Default::default())
- [ ] L199:22 - replace / with % in InductorBundle::pairs_trapezoidal
- [ ] L199:22 - replace / with * in InductorBundle::pairs_trapezoidal
- [ ] L199:29 - replace * with + in InductorBundle::pairs_trapezoidal
- [ ] L199:29 - replace * with / in InductorBundle::pairs_trapezoidal
- [ ] L212:45 - delete - in InductorBundle::pairs_trapezoidal
- [ ] L215:34 - delete - in InductorBundle::pairs_trapezoidal
- [ ] L222:9 - replace InductorBundle::triples_trapezoidal -> Triples<Numeric, 4> with Triples::new(Default::default())
- [ ] L228:9 - replace InductorBundle::pairs_bdf -> Pairs<Numeric, 2> with Pairs::new(Default::default())
- [ ] L245:45 - delete - in InductorBundle::pairs_bdf
- [ ] L248:34 - delete - in InductorBundle::pairs_bdf

### `src/models/integrator/mod.rs` (1)

- [ ] L167:27 - replace < with <= in IntegratorBundle::update_previous_output

### `src/models/isource/mod.rs` (1)

- [ ] L55:63 - delete - in ISourceBundle::pairs

### `src/models/isource_pulse/mod.rs` (20)

- [ ] L134:63 - delete - in ISourcePulseBundle::pairs
- [ ] L145:9 - replace ISourcePulseBundle::pairs_at_time -> Pairs<Numeric, 2> with Pairs::new(Default::default())
- [ ] L148:63 - delete - in ISourcePulseBundle::pairs_at_time
- [ ] L151:44 - delete - in ISourcePulseBundle::pairs_at_time
- [ ] L166:45 - replace > with >= in ISourcePulseBundle::current_at_time
- [ ] L175:21 - replace < with == in ISourcePulseBundle::current_at_time
- [ ] L175:21 - replace < with > in ISourcePulseBundle::current_at_time
- [ ] L175:21 - replace < with <= in ISourcePulseBundle::current_at_time
- [ ] L178:18 - replace - with + in ISourcePulseBundle::current_at_time
- [ ] L178:18 - replace - with / in ISourcePulseBundle::current_at_time
- [ ] L185:27 - replace < with <= in ISourcePulseBundle::current_at_time
- [ ] L187:31 - replace > with >= in ISourcePulseBundle::current_at_time
- [ ] L188:44 - replace / with % in ISourcePulseBundle::current_at_time
- [ ] L188:44 - replace / with * in ISourcePulseBundle::current_at_time
- [ ] L189:36 - replace - with + in ISourcePulseBundle::current_at_time
- [ ] L196:34 - replace < with <= in ISourcePulseBundle::current_at_time
- [ ] L198:31 - replace > with >= in ISourcePulseBundle::current_at_time
- [ ] L199:66 - replace / with % in ISourcePulseBundle::current_at_time
- [ ] L199:66 - replace / with * in ISourcePulseBundle::current_at_time
- [ ] L200:36 - replace - with + in ISourcePulseBundle::current_at_time

### `src/models/isource_sine/mod.rs` (9)

- [ ] L61:63 - delete - in ISourceSinBundle::pairs
- [ ] L84:63 - delete - in ISourceSinBundle::ac_pairs
- [ ] L95:9 - replace ISourceSinBundle::pairs_at_time -> Pairs<Numeric, 2> with Pairs::new(Default::default())
- [ ] L97:51 - replace * with + in ISourceSinBundle::pairs_at_time
- [ ] L97:51 - replace * with / in ISourceSinBundle::pairs_at_time
- [ ] L97:64 - replace * with + in ISourceSinBundle::pairs_at_time
- [ ] L97:64 - replace * with / in ISourceSinBundle::pairs_at_time
- [ ] L104:63 - delete - in ISourceSinBundle::pairs_at_time
- [ ] L107:44 - delete - in ISourceSinBundle::pairs_at_time

### `src/models/isource_step/mod.rs` (4)

- [ ] L64:63 - delete - in ISourceStepBundle::pairs
- [ ] L85:9 - replace ISourceStepBundle::pairs_at_time -> Pairs<Numeric, 2> with Pairs::new(Default::default())
- [ ] L88:63 - delete - in ISourceStepBundle::pairs_at_time
- [ ] L91:44 - delete - in ISourceStepBundle::pairs_at_time

### `src/models/mod.rs` (26)

- [ ] L297:5 - replace numeric_triples_to_complex -> Triples<ComplexNumeric, 6> with Triples::new(Default::default())
- [ ] L383:13 - delete match arm Self::Integrator(_) in Element::get_time_variant_pairs
- [ ] L384:13 - delete match arm Self::VCVS(_) in Element::get_time_variant_pairs
- [ ] L385:13 - delete match arm Self::VCCS(_) in Element::get_time_variant_pairs
- [ ] L386:13 - delete match arm Self::CCCS(_) in Element::get_time_variant_pairs
- [ ] L387:13 - delete match arm Self::CCVS(_) in Element::get_time_variant_pairs
- [ ] L409:13 - delete match arm Self::VCVS(_) in Element::get_time_variant_pairs_bdf
- [ ] L410:13 - delete match arm Self::VCCS(_) in Element::get_time_variant_pairs_bdf
- [ ] L411:13 - delete match arm Self::CCCS(_) in Element::get_time_variant_pairs_bdf
- [ ] L412:13 - delete match arm Self::CCVS(_) in Element::get_time_variant_pairs_bdf
- [ ] L433:13 - delete match arm Self::VCVS(_) in Element::get_time_variant_pairs_trapezoidal
- [ ] L434:13 - delete match arm Self::VCCS(_) in Element::get_time_variant_pairs_trapezoidal
- [ ] L435:13 - delete match arm Self::CCCS(_) in Element::get_time_variant_pairs_trapezoidal
- [ ] L436:13 - delete match arm Self::CCVS(_) in Element::get_time_variant_pairs_trapezoidal
- [ ] L454:13 - delete match arm Self::VCVS(_) in Element::get_nonlinear_triples
- [ ] L455:13 - delete match arm Self::VCCS(_) in Element::get_nonlinear_triples
- [ ] L456:13 - delete match arm Self::CCCS(_) in Element::get_nonlinear_triples
- [ ] L457:13 - delete match arm Self::CCVS(_) in Element::get_nonlinear_triples
- [ ] L472:13 - delete match arm Self::VCVS(_) in Element::get_nonlinear_pairs
- [ ] L473:13 - delete match arm Self::VCCS(_) in Element::get_nonlinear_pairs
- [ ] L474:13 - delete match arm Self::CCCS(_) in Element::get_nonlinear_pairs
- [ ] L475:13 - delete match arm Self::CCVS(_) in Element::get_nonlinear_pairs
- [ ] L783:13 - delete match arm Self::Capacitor(ele) in Element::resolve_variables
- [ ] L784:13 - delete match arm Self::Inductor(ele) in Element::resolve_variables
- [ ] L860:9 - replace && with || in validate_and_setup_coupled_inductor
- [ ] L903:5 - replace has_valid_connections -> bool with true

### `src/models/mosfet/mos0.rs` (40)

- [ ] L97:9 - replace Mos0Bundle::set_ac_mode with ()
- [ ] L102:9 - replace Mos0Bundle::clear_ac_mode with ()
- [ ] L107:9 - replace Mos0Bundle::is_in_ac_mode -> bool with true
- [ ] L107:9 - replace Mos0Bundle::is_in_ac_mode -> bool with false
- [ ] L118:32 - replace - with + in Mos0Bundle::small_signal_params
- [ ] L118:32 - replace - with / in Mos0Bundle::small_signal_params
- [ ] L121:33 - replace > with == in Mos0Bundle::small_signal_params
- [ ] L121:33 - replace > with < in Mos0Bundle::small_signal_params
- [ ] L121:33 - replace > with >= in Mos0Bundle::small_signal_params
- [ ] L122:17 - replace * with + in Mos0Bundle::small_signal_params
- [ ] L122:17 - replace * with / in Mos0Bundle::small_signal_params
- [ ] L122:23 - replace / with % in Mos0Bundle::small_signal_params
- [ ] L122:23 - replace / with * in Mos0Bundle::small_signal_params
- [ ] L129:27 - replace > with == in Mos0Bundle::small_signal_params
- [ ] L129:27 - replace > with < in Mos0Bundle::small_signal_params
- [ ] L129:27 - replace > with >= in Mos0Bundle::small_signal_params
- [ ] L131:16 - replace / with % in Mos0Bundle::small_signal_params
- [ ] L131:16 - replace / with * in Mos0Bundle::small_signal_params
- [ ] L156:30 - replace - with + in Mos0Bundle::triples
- [ ] L157:29 - replace - with + in Mos0Bundle::triples
- [ ] L157:29 - replace - with / in Mos0Bundle::triples
- [ ] L165:66 - delete - in Mos0Bundle::triples
- [ ] L165:79 - delete - in Mos0Bundle::triples
- [ ] L177:9 - replace Mos0Bundle::ac_triples_numeric -> Triples<Numeric, 4> with Triples::new(Default::default())
- [ ] L188:33 - delete - in Mos0Bundle::ac_triples_numeric
- [ ] L189:33 - delete - in Mos0Bundle::ac_triples_numeric
- [ ] L201:33 - delete - in Mos0Bundle::ac_triples_numeric
- [ ] L202:33 - delete - in Mos0Bundle::ac_triples_numeric
- [ ] L206:37 - delete - in Mos0Bundle::ac_triples_numeric
- [ ] L220:9 - replace Mos0Bundle::ac_triples -> Triples<ComplexNumeric, 4> with Triples::new(Default::default())
- [ ] L238:33 - delete - in Mos0Bundle::ac_triples
- [ ] L239:33 - delete - in Mos0Bundle::ac_triples
- [ ] L251:33 - delete - in Mos0Bundle::ac_triples
- [ ] L252:33 - delete - in Mos0Bundle::ac_triples
- [ ] L257:37 - delete - in Mos0Bundle::ac_triples
- [ ] L283:30 - replace - with + in Mos0Bundle::pairs
- [ ] L284:29 - replace - with + in Mos0Bundle::pairs
- [ ] L284:29 - replace - with / in Mos0Bundle::pairs
- [ ] L293:34 - delete - in Mos0Bundle::pairs
- [ ] L299:9 - replace Mos0Bundle::g_idx -> Option<usize> with Some(0)

### `src/models/spice_utils.rs` (4)

- [ ] L95:9 - replace SpiceParser<'a>::parse_optional_value -> Numeric with Default::default()
- [ ] L103:9 - replace SpiceParser<'a>::skip with ()
- [ ] L147:9 - delete match arm 'f' | 'F' in parse_spice_value
- [ ] L209:15 - replace < with <= in validate_min_token_count

### `src/models/summer/mod.rs` (2)

- [ ] L124:9 - replace SummerBundle::pairs -> Pairs<Numeric, 0> with Pairs::new(Default::default())
- [ ] L163:9 - replace SummerBundle::inputs -> &[Variable] with Vec::leak(Vec::new())

### `src/models/summer/spice.rs` (4)

- [ ] L16:5 - replace parse_gain -> Result<Numeric, FrontendError> with Ok(Default::default())
- [ ] L52:52 - replace + with - in <impl ProcessSpiceElement for SummerBundle>::process
- [ ] L52:52 - replace + with * in <impl ProcessSpiceElement for SummerBundle>::process
- [ ] L66:32 - replace != with == in <impl ProcessSpiceElement for SummerBundle>::process

### `src/models/terminal_utils.rs` (1)

- [ ] L241:41 - delete - in symmetric_conductance_pairs

### `src/models/vsource/mod.rs` (4)

- [ ] L115:41 - delete - in VSourceBundle::triples
- [ ] L116:41 - delete - in VSourceBundle::triples
- [ ] L125:9 - replace VSourceBundle::triple_idx -> Option<TripleIdx<4>> with None
- [ ] L148:17 - delete - in VSourceBundle::ac_triples

### `src/models/vsource_sine/mod.rs` (9)

- [ ] L61:9 - replace VSourceSinBundle::branch_idx -> usize with 0
- [ ] L71:9 - replace VSourceSinBundle::node1_idx -> Option<usize> with Some(1)
- [ ] L100:41 - delete - in VSourceSinBundle::triples
- [ ] L101:41 - delete - in VSourceSinBundle::triples
- [ ] L110:9 - replace VSourceSinBundle::triple_idx -> Option<TripleIdx<4>> with None
- [ ] L125:9 - replace VSourceSinBundle::ac_triples -> Triples<ComplexNumeric, 4> with Triples::new(Default::default())
- [ ] L133:17 - delete - in VSourceSinBundle::ac_triples
- [ ] L178:9 - replace VSourceSinBundle::ac_pairs -> Pairs<ComplexNumeric, 2> with Pairs::new(Default::default())
- [ ] L192:9 - replace VSourceSinBundle::set_voltage with ()

### `src/models/vsource_sine/spice.rs` (5)

- [ ] L34:44 - replace - with + in <impl ProcessSpiceElement for VSourceSinBundle>::process
- [ ] L34:66 - replace - with + in <impl ProcessSpiceElement for VSourceSinBundle>::process
- [ ] L42:44 - replace - with + in <impl ProcessSpiceElement for VSourceSinBundle>::process
- [ ] L42:66 - replace - with + in <impl ProcessSpiceElement for VSourceSinBundle>::process
- [ ] L48:25 - replace < with > in <impl ProcessSpiceElement for VSourceSinBundle>::process

### `src/models/vsource_step/mod.rs` (6)

- [ ] L57:9 - replace VSourceStepBundle::branch_idx -> usize with 0
- [ ] L96:41 - delete - in VSourceStepBundle::triples
- [ ] L97:41 - delete - in VSourceStepBundle::triples
- [ ] L106:9 - replace VSourceStepBundle::triple_idx -> Option<TripleIdx<4>> with None
- [ ] L134:9 - replace VSourceStepBundle::ac_pairs -> Pairs<ComplexNumeric, 2> with Pairs::new(Default::default())
- [ ] L148:9 - replace VSourceStepBundle::set_voltage with ()

### `src/models/vsource_step/spice.rs` (1)

- [ ] L49:25 - replace < with > in <impl ProcessSpiceElement for VSourceStepBundle>::process

### `src/network/mod.rs` (3)

- [ ] L27:5 - replace run_sim -> Result<SimulationResults, SimulatorError> with Ok(Default::default())
- [ ] L34:5 - replace network_loop with ()
- [ ] L67:5 - replace handle_network_connection -> Result<(), Box<dyn std::error::Error>> with Ok(())

### `src/sim/ac.rs` (65)

- [ ] L68:39 - replace == with != in extract_op_voltages_from_op_result
- [ ] L78:5 - replace get_node_voltage -> Numeric with Default::default()
- [ ] L84:5 - replace extract_diode_params -> Numeric with Default::default()
- [ ] L85:26 - replace * with + in extract_diode_params
- [ ] L85:26 - replace * with / in extract_diode_params
- [ ] L85:46 - replace / with % in extract_diode_params
- [ ] L85:46 - replace / with * in extract_diode_params
- [ ] L85:59 - replace * with + in extract_diode_params
- [ ] L85:59 - replace * with / in extract_diode_params
- [ ] L85:66 - replace - with + in extract_diode_params
- [ ] L85:66 - replace - with / in extract_diode_params
- [ ] L96:24 - replace * with + in extract_bjt_params
- [ ] L96:24 - replace * with / in extract_bjt_params
- [ ] L97:27 - replace * with + in extract_bjt_params
- [ ] L97:27 - replace * with / in extract_bjt_params
- [ ] L97:49 - replace / with % in extract_bjt_params
- [ ] L97:49 - replace / with * in extract_bjt_params
- [ ] L97:66 - replace - with + in extract_bjt_params
- [ ] L97:66 - replace - with / in extract_bjt_params
- [ ] L98:28 - replace * with + in extract_bjt_params
- [ ] L98:28 - replace * with / in extract_bjt_params
- [ ] L99:20 - replace / with % in extract_bjt_params
- [ ] L99:20 - replace / with * in extract_bjt_params
- [ ] L111:28 - replace - with + in extract_mosfet_params
- [ ] L111:28 - replace - with / in extract_mosfet_params
- [ ] L112:30 - replace > with == in extract_mosfet_params
- [ ] L112:30 - replace > with < in extract_mosfet_params
- [ ] L112:30 - replace > with >= in extract_mosfet_params
- [ ] L113:20 - replace * with + in extract_mosfet_params
- [ ] L113:20 - replace * with / in extract_mosfet_params
- [ ] L113:34 - replace * with + in extract_mosfet_params
- [ ] L113:34 - replace * with / in extract_mosfet_params
- [ ] L150:9 - delete match arm crate::models::Element::Bjt0(bjt) in process_element_for_small_signal
- [ ] L158:9 - delete match arm crate::models::Element::Bjt1(_) in process_element_for_small_signal
- [ ] L163:9 - delete match arm crate::models::Element::Mos0(mos) in process_element_for_small_signal
- [ ] L181:5 - replace diode_voltage -> Option<Numeric> with Some(Default::default())
- [ ] L186:47 - replace - with + in diode_voltage
- [ ] L194:5 - replace bjt_bias -> Option<(Numeric, Numeric)> with None
- [ ] L194:5 - replace bjt_bias -> Option<(Numeric, Numeric)> with Some((Default::default(), Default::default()))
- [ ] L197:23 - replace && with || in bjt_bias
- [ ] L197:46 - replace && with || in bjt_bias
- [ ] L203:18 - replace - with + in bjt_bias
- [ ] L203:18 - replace - with / in bjt_bias
- [ ] L203:43 - replace - with + in bjt_bias
- [ ] L203:43 - replace - with / in bjt_bias
- [ ] L211:5 - replace mos_bias -> Option<(Numeric, Numeric)> with None
- [ ] L211:5 - replace mos_bias -> Option<(Numeric, Numeric)> with Some((Default::default(), Default::default()))
- [ ] L214:23 - replace && with || in mos_bias
- [ ] L214:42 - replace && with || in mos_bias
- [ ] L220:18 - replace - with + in mos_bias
- [ ] L220:18 - replace - with / in mos_bias
- [ ] L220:38 - replace - with + in mos_bias
- [ ] L220:38 - replace - with / in mos_bias
- [ ] L254:9 - delete match arm crate::models::Element::Bjt0(bjt) in linearize_element_for_ac
- [ ] L261:9 - delete match arm crate::models::Element::Bjt1(_) in linearize_element_for_ac
- [ ] L265:9 - delete match arm crate::models::Element::Mos0(mos) in linearize_element_for_ac
- [ ] L286:35 - replace - with + in generate_frequencies
- [ ] L294:39 - replace - with + in generate_frequencies
- [ ] L294:39 - replace - with / in generate_frequencies
- [ ] L294:53 - replace / with % in generate_frequencies
- [ ] L294:53 - replace / with * in generate_frequencies
- [ ] L302:39 - replace - with + in generate_frequencies
- [ ] L302:39 - replace - with / in generate_frequencies
- [ ] L302:53 - replace / with % in generate_frequencies
- [ ] L302:53 - replace / with * in generate_frequencies

### `src/sim/autotune.rs` (41)

- [ ] L122:9 - delete match arm Element::Resistor(res) in analyze_circuit_elements
- [ ] L123:9 - delete match arm Element::Capacitor(cap) in analyze_circuit_elements
- [ ] L127:9 - delete match arm Element::Inductor(ind) in analyze_circuit_elements
- [ ] L131:9 - delete match arm Element::Diode(_) in analyze_circuit_elements
- [ ] L135:9 - delete match arm Element::Mos0(_) in analyze_circuit_elements
- [ ] L143:8 - delete ! in analyze_circuit_elements
- [ ] L157:5 - replace analyze_rc_time_constants with ()
- [ ] L164:58 - replace * with + in analyze_rc_time_constants
- [ ] L164:58 - replace * with / in analyze_rc_time_constants
- [ ] L176:5 - replace analyze_rl_time_constants with ()
- [ ] L183:57 - replace / with % in analyze_rl_time_constants
- [ ] L183:57 - replace / with * in analyze_rl_time_constants
- [ ] L191:5 - replace update_time_constants with ()
- [ ] L194:26 - replace > with == in update_time_constants
- [ ] L194:26 - replace > with < in update_time_constants
- [ ] L194:26 - replace > with >= in update_time_constants
- [ ] L194:34 - replace && with || in update_time_constants
- [ ] L194:40 - replace < with == in update_time_constants
- [ ] L194:40 - replace < with > in update_time_constants
- [ ] L194:40 - replace < with <= in update_time_constants
- [ ] L222:23 - replace && with || in suggest_integration_method
- [ ] L240:5 - replace suggest_optimal_timestep -> Option<Numeric> with None
- [ ] L240:5 - replace suggest_optimal_timestep -> Option<Numeric> with Some(Default::default())
- [ ] L243:41 - replace / with % in suggest_optimal_timestep
- [ ] L243:41 - replace / with * in suggest_optimal_timestep
- [ ] L252:5 - replace suggest_ac_parameters_based_on_circuit with ()
- [ ] L259:47 - replace * with + in suggest_ac_parameters_based_on_circuit
- [ ] L259:47 - replace * with / in suggest_ac_parameters_based_on_circuit
- [ ] L260:46 - replace / with % in suggest_ac_parameters_based_on_circuit
- [ ] L260:46 - replace / with * in suggest_ac_parameters_based_on_circuit
- [ ] L260:56 - replace * with + in suggest_ac_parameters_based_on_circuit
- [ ] L260:56 - replace * with / in suggest_ac_parameters_based_on_circuit
- [ ] L261:46 - replace / with % in suggest_ac_parameters_based_on_circuit
- [ ] L261:46 - replace / with * in suggest_ac_parameters_based_on_circuit
- [ ] L261:56 - replace * with + in suggest_ac_parameters_based_on_circuit
- [ ] L261:56 - replace * with / in suggest_ac_parameters_based_on_circuit
- [ ] L266:18 - replace / with % in suggest_ac_parameters_based_on_circuit
- [ ] L266:18 - replace / with * in suggest_ac_parameters_based_on_circuit
- [ ] L266:26 - replace > with == in suggest_ac_parameters_based_on_circuit
- [ ] L266:26 - replace > with < in suggest_ac_parameters_based_on_circuit
- [ ] L266:26 - replace > with >= in suggest_ac_parameters_based_on_circuit

### `src/sim/integration/bdf.rs` (2)

- [ ] L179:9 - replace <impl IntegrationMethod for BDF>::capacitor_history_current -> Numeric with Default::default()
- [ ] L187:9 - replace <impl IntegrationMethod for BDF>::inductor_history_current -> Numeric with Default::default()

### `src/sim/mod.rs` (30)

- [ ] L172:17 - delete match arm SimulationOption::IntegrationMethod(method) in Simulator<SO>::get_integration_method
- [ ] L181:9 - replace Simulator<SO>::get_gmin -> Numeric with Default::default()
- [ ] L184:17 - delete match arm SimulationOption::GMin(value) in Simulator<SO>::get_gmin
- [ ] L252:9 - replace Simulator<SO>::init_solver -> Result<(), SimulatorError> with Ok(())
- [ ] L311:12 - delete ! in Simulator<SO>::find_op
- [ ] L325:35 - replace > with == in Simulator<SO>::find_op
- [ ] L325:35 - replace > with < in Simulator<SO>::find_op
- [ ] L325:35 - replace > with >= in Simulator<SO>::find_op
- [ ] L506:13 - delete match arm (Some(b), None) in Simulator<SO>::guess_bjt
- [ ] L507:13 - delete match arm (None, Some(e)) in Simulator<SO>::guess_bjt
- [ ] L507:49 - delete - in Simulator<SO>::guess_bjt
- [ ] L532:9 - replace Simulator<SO>::voltage_var_mask -> Vec<bool> with vec![]
- [ ] L532:9 - replace Simulator<SO>::voltage_var_mask -> Vec<bool> with vec![true]
- [ ] L532:9 - replace Simulator<SO>::voltage_var_mask -> Vec<bool> with vec![false]
- [ ] L534:35 - replace == with != in Simulator<SO>::voltage_var_mask
- [ ] L553:37 - replace / with * in Simulator<SO>::adjust_timestep
- [ ] L558:47 - replace / with * in Simulator<SO>::adjust_timestep
- [ ] L562:63 - replace * with / in Simulator<SO>::adjust_timestep
- [ ] L565:42 - replace / with * in Simulator<SO>::adjust_timestep
- [ ] L566:26 - replace > with >= in Simulator<SO>::adjust_timestep
- [ ] L568:33 - replace < with == in Simulator<SO>::adjust_timestep
- [ ] L568:33 - replace < with > in Simulator<SO>::adjust_timestep
- [ ] L568:33 - replace < with <= in Simulator<SO>::adjust_timestep
- [ ] L593:53 - replace - with + in Simulator<SO>::update_capacitor_voltages
- [ ] L618:13 - replace - with + in Simulator<SO>::inductor_voltage
- [ ] L618:13 - replace - with / in Simulator<SO>::inductor_voltage
- [ ] L641:9 - replace Simulator<SO>::apply_coupled_update with ()
- [ ] L666:17 - delete match arm Element::Inductor(ind) in Simulator<SO>::update_inductor_currents
- [ ] L686:17 - delete match arm Element::CoupledInductors(coupled) in Simulator<SO>::update_inductor_currents
- [ ] L695:9 - replace <impl Debug for Simulator<SO>>::fmt -> fmt::Result with Ok(Default::default())

### `src/sim/newton_armijo.rs` (36)

- [ ] L41:31 - replace * with + in limit_voltage_changes
- [ ] L41:31 - replace * with / in limit_voltage_changes
- [ ] L48:64 - replace && with || in limit_voltage_changes
- [ ] L48:79 - replace > with == in limit_voltage_changes
- [ ] L48:79 - replace > with < in limit_voltage_changes
- [ ] L48:79 - replace > with >= in limit_voltage_changes
- [ ] L49:52 - replace + with * in limit_voltage_changes
- [ ] L99:9 - replace <impl ResidualNorm for Simulator<SO>>::compute_residual_norm -> Numeric with Default::default()
- [ ] L187:31 - replace + with * in NewtonArmijo::solve_with_strategy
- [ ] L194:27 - replace += with -= in NewtonArmijo::solve_with_strategy
- [ ] L194:27 - replace += with *= in NewtonArmijo::solve_with_strategy
- [ ] L199:27 - replace += with -= in NewtonArmijo::solve_with_strategy
- [ ] L199:27 - replace += with *= in NewtonArmijo::solve_with_strategy
- [ ] L204:24 - replace += with -= in NewtonArmijo::solve_with_strategy
- [ ] L204:24 - replace += with *= in NewtonArmijo::solve_with_strategy
- [ ] L211:70 - replace * with + in NewtonArmijo::solve_with_strategy
- [ ] L211:70 - replace * with / in NewtonArmijo::solve_with_strategy
- [ ] L233:30 - replace += with -= in NewtonArmijo::solve_with_strategy
- [ ] L233:30 - replace += with *= in NewtonArmijo::solve_with_strategy
- [ ] L239:34 - replace > with == in NewtonArmijo::solve_with_strategy
- [ ] L239:34 - replace > with < in NewtonArmijo::solve_with_strategy
- [ ] L239:34 - replace > with >= in NewtonArmijo::solve_with_strategy
- [ ] L246:26 - replace += with *= in NewtonArmijo::solve_with_strategy
- [ ] L249:62 - replace * with + in NewtonArmijo::solve_with_strategy
- [ ] L249:62 - replace * with / in NewtonArmijo::solve_with_strategy
- [ ] L340:30 - replace * with + in NewtonArmijo::armijo_backtrack
- [ ] L340:30 - replace * with / in NewtonArmijo::armijo_backtrack
- [ ] L380:30 - delete - in NewtonArmijo::armijo_backtrack
- [ ] L380:75 - replace * with + in NewtonArmijo::armijo_backtrack
- [ ] L380:75 - replace * with / in NewtonArmijo::armijo_backtrack
- [ ] L382:34 - replace < with == in NewtonArmijo::armijo_backtrack
- [ ] L382:34 - replace < with > in NewtonArmijo::armijo_backtrack
- [ ] L382:34 - replace < with <= in NewtonArmijo::armijo_backtrack
- [ ] L382:50 - replace || with && in NewtonArmijo::armijo_backtrack
- [ ] L382:71 - replace <= with > in NewtonArmijo::armijo_backtrack
- [ ] L385:49 - replace + with * in NewtonArmijo::armijo_backtrack

### `src/sim/newton_profiling.rs` (15)

- [ ] L36:9 - replace NewtonProfile::print_report with ()
- [ ] L42:28 - replace > with == in NewtonProfile::print_report
- [ ] L42:28 - replace > with < in NewtonProfile::print_report
- [ ] L42:28 - replace > with >= in NewtonProfile::print_report
- [ ] L68:28 - replace > with == in NewtonProfile::print_report
- [ ] L68:28 - replace > with < in NewtonProfile::print_report
- [ ] L68:28 - replace > with >= in NewtonProfile::print_report
- [ ] L100:5 - replace start_profile with ()
- [ ] L107:5 - replace get_profile -> NewtonProfile with Default::default()
- [ ] L122:5 - replace update_profile with ()
- [ ] L148:9 - replace Timer::elapsed_ms -> f64 with 0.0
- [ ] L148:9 - replace Timer::elapsed_ms -> f64 with 1.0
- [ ] L148:9 - replace Timer::elapsed_ms -> f64 with -1.0
- [ ] L148:44 - replace * with + in Timer::elapsed_ms
- [ ] L148:44 - replace * with / in Timer::elapsed_ms

### `src/sim/tran.rs` (3)

- [ ] L31:13 - delete match arm Element::Capacitor(cap) in <impl TranSimulation<SO> for Simulator<SO>>::run_tran
- [ ] L32:13 - delete match arm Element::Inductor(ind) in <impl TranSimulation<SO> for Simulator<SO>>::run_tran
- [ ] L40:35 - replace <= with > in <impl TranSimulation<SO> for Simulator<SO>>::run_tran

### `src/solver/faer.rs` (2)

- [ ] L160:9 - replace <impl Solver for FaerSolver>::residual_norm -> Numeric with Default::default()
- [ ] L174:9 - replace <impl Solver for FaerSolver>::clear_values with ()

### `src/solver/faer_sparse.rs` (14)

- [ ] L103:9 - replace <impl Solver for FaerSparseSolver>::residual_norm -> Numeric with Default::default()
- [ ] L107:18 - replace < with == in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L107:18 - replace < with > in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L107:18 - replace < with <= in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L107:22 - replace && with || in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L107:27 - replace < with == in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L107:27 - replace < with > in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L107:27 - replace < with <= in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L112:18 - replace -= with += in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L112:18 - replace -= with /= in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L114:35 - replace * with + in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L114:35 - replace * with / in <impl Solver for FaerSparseSolver>::residual_norm
- [ ] L118:9 - replace <impl Solver for FaerSparseSolver>::clear_values with ()
- [ ] L144:48 - replace || with && in <impl Solver for FaerSparseSolver>::solve_cplx

### `src/solver/nalgebra.rs` (12)

- [ ] L98:9 - replace <impl Solver for NalgebraSolver>::residual_norm -> Numeric with Default::default()
- [ ] L104:9 - replace <impl Solver for NalgebraSolver>::clear_values with ()
- [ ] L113:9 - replace <impl Solver for NalgebraSolver>::try_init -> Result<(), SolverError> with Ok(())
- [ ] L134:9 - replace <impl std::fmt::Debug for NalgebraSolver>::fmt -> std::fmt::Result with Ok(Default::default())
- [ ] L138:31 - replace * with + in <impl std::fmt::Debug for NalgebraSolver>::fmt
- [ ] L138:31 - replace * with / in <impl std::fmt::Debug for NalgebraSolver>::fmt
- [ ] L138:52 - replace <= with > in <impl std::fmt::Debug for NalgebraSolver>::fmt
- [ ] L149:29 - replace <= with > in <impl std::fmt::Debug for NalgebraSolver>::fmt
- [ ] L159:36 - replace * with + in <impl std::fmt::Debug for NalgebraSolver>::fmt
- [ ] L159:36 - replace * with / in <impl std::fmt::Debug for NalgebraSolver>::fmt
- [ ] L159:62 - replace <= with > in <impl std::fmt::Debug for NalgebraSolver>::fmt
- [ ] L170:34 - replace <= with > in <impl std::fmt::Debug for NalgebraSolver>::fmt

### `src/solver/rsparse.rs` (37)

- [ ] L104:38 - replace += with -= in <impl Solver for RSparseSolver>::insert_cplx_b
- [ ] L104:38 - replace += with *= in <impl Solver for RSparseSolver>::insert_cplx_b
- [ ] L145:9 - replace <impl Solver for RSparseSolver>::residual_norm -> Numeric with Default::default()
- [ ] L147:18 - replace < with == in <impl Solver for RSparseSolver>::residual_norm
- [ ] L147:18 - replace < with > in <impl Solver for RSparseSolver>::residual_norm
- [ ] L147:18 - replace < with <= in <impl Solver for RSparseSolver>::residual_norm
- [ ] L147:35 - replace && with || in <impl Solver for RSparseSolver>::residual_norm
- [ ] L147:40 - replace < with == in <impl Solver for RSparseSolver>::residual_norm
- [ ] L147:40 - replace < with > in <impl Solver for RSparseSolver>::residual_norm
- [ ] L147:40 - replace < with <= in <impl Solver for RSparseSolver>::residual_norm
- [ ] L154:40 - replace -= with += in <impl Solver for RSparseSolver>::residual_norm
- [ ] L154:40 - replace -= with /= in <impl Solver for RSparseSolver>::residual_norm
- [ ] L155:35 - replace * with + in <impl Solver for RSparseSolver>::residual_norm
- [ ] L155:35 - replace * with / in <impl Solver for RSparseSolver>::residual_norm
- [ ] L159:9 - replace <impl Solver for RSparseSolver>::clear_values with ()
- [ ] L194:32 - replace || with && in <impl Solver for RSparseSolver>::try_init
- [ ] L201:33 - replace || with && in <impl Solver for RSparseSolver>::try_init
- [ ] L222:39 - replace + with * in <impl Solver for RSparseSolver>::try_init
- [ ] L223:34 - replace + with * in <impl Solver for RSparseSolver>::try_init
- [ ] L224:34 - replace + with * in <impl Solver for RSparseSolver>::try_init
- [ ] L224:47 - replace + with * in <impl Solver for RSparseSolver>::try_init
- [ ] L283:30 - replace * with + in RSparseSolver::update_cplx_from_hashmap
- [ ] L284:30 - replace * with + in RSparseSolver::update_cplx_from_hashmap
- [ ] L305:70 - replace + with * in RSparseSolver::update_cplx_from_hashmap
- [ ] L309:21 - replace + with - in RSparseSolver::update_cplx_from_hashmap
- [ ] L309:21 - replace + with * in RSparseSolver::update_cplx_from_hashmap
- [ ] L348:54 - replace += with -= in RSparseSolver::build_from_entries
- [ ] L379:21 - replace + with * in RSparseSolver::build_from_entries
- [ ] L394:9 - replace RSparseSolver::build_entry_index_cache with ()
- [ ] L398:25 - replace < with == in RSparseSolver::build_entry_index_cache
- [ ] L398:25 - replace < with > in RSparseSolver::build_entry_index_cache
- [ ] L398:25 - replace < with <= in RSparseSolver::build_entry_index_cache
- [ ] L410:39 - replace || with && in RSparseSolver::update_values_fast
- [ ] L410:63 - replace != with == in RSparseSolver::update_values_fast
- [ ] L426:5 - replace try_symbolic_factorization -> Result<Option<Symb>, SolverError> with Ok(None)
- [ ] L426:5 - replace try_symbolic_factorization -> Result<Option<Symb>, SolverError> with Ok(Some(Default::default()))
- [ ] L443:27 - delete - in generate_complex_entries

### `src/solver/selector.rs` (11)

- [ ] L40:48 - replace match guard vars <= self.circuit_size_threshold with true in SolverSelector::select_solver
- [ ] L40:48 - replace match guard vars <= self.circuit_size_threshold with false in SolverSelector::select_solver
- [ ] L40:53 - replace <= with > in SolverSelector::select_solver
- [ ] L52:17 - replace < with == in SolverSelector::select_best_solver
- [ ] L52:17 - replace < with > in SolverSelector::select_best_solver
- [ ] L52:17 - replace < with <= in SolverSelector::select_best_solver
- [ ] L62:56 - replace < with <= in SolverSelector::recommend_solver
- [ ] L65:56 - replace < with <= in SolverSelector::recommend_solver
- [ ] L69:48 - replace match guard vars <= self.circuit_size_threshold with true in SolverSelector::recommend_solver
- [ ] L69:48 - replace match guard vars <= self.circuit_size_threshold with false in SolverSelector::recommend_solver
- [ ] L69:53 - replace <= with > in SolverSelector::recommend_solver

