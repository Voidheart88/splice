#![cfg(feature = "bench-internals")]

use std::hint::black_box;

use criterion::BatchSize;
use criterion::Criterion;

use splice::bench_prelude::*;

pub fn faer_sparse_insert_a_benchmark(c: &mut Criterion) {
    let mut solver = FaerSparseSolver::new(3).unwrap();

    let mut values = Vec::new();
    for val in 0..10 {
        let row = val % 3;
        let col = (10 - val) % 3;
        values.push((row, col, val as Numeric));
    }

    c.bench_function("FaerSparse::insert a", |b| {
        b.iter(|| {
            for value in values.iter() {
                solver.insert_a(value);
                black_box(());
            }
        });
    });
}

pub fn faer_sparse_insert_b_benchmark(c: &mut Criterion) {
    let mut solver = FaerSparseSolver::new(3).unwrap();

    let mut values = Vec::new();
    for val in 0..10 {
        let row = val % 3;
        values.push((row, val as Numeric));
    }

    c.bench_function("FaerSparse::insert b", |b| {
        b.iter(|| {
            for value in values.iter() {
                solver.insert_b(value);
                black_box(());
            }
        });
    });
}

pub fn faer_sparse_insert_a_1000_benchmark(c: &mut Criterion) {
    let mut solver = FaerSparseSolver::new(1000).unwrap();

    let mut values = Vec::new();
    for val in 0..1000 {
        let row = val % 1000;
        let col = (1000 - val) % 1000;
        values.push((row, col, val as Numeric));
    }

    c.bench_function("FaerSparse::insert a 10k", |b| {
        b.iter(|| {
            for value in values.iter() {
                solver.insert_a(value);
                black_box(());
            }
        });
    });
}

pub fn faer_sparse_solve(c: &mut Criterion) {
    let mut group = c.benchmark_group("FaerSparse::solve");

    group.bench_function("FaerSparse::solve random n=10,s=0.5 system", |b| {
        const SIZE: usize = 10;
        const SPARSITY: Numeric = 0.5;

        b.iter_batched(
            || {
                let (a_mat, b_vec, _x_vec) = generate_solvable_system(SIZE, SPARSITY);
                let mut solver = FaerSparseSolver::new(SIZE).unwrap();

                for (idx, row) in a_mat.iter().enumerate() {
                    for (idy, val) in row.iter().enumerate() {
                        solver.insert_a(&(idx, idy, *val));
                    }
                }

                for (idx, entry) in b_vec.iter().enumerate() {
                    solver.insert_b(&(idx, *entry));
                }

                solver
            },
            |mut solver| {
                black_box(solver.solve().unwrap());
            },
            BatchSize::SmallInput,
        );
    });

    group.bench_function("FaerSparse::solve random n=100,s=0.1 system", |b| {
        const SIZE: usize = 100;
        const SPARSITY: Numeric = 0.1;

        b.iter_batched(
            || {
                let (a_mat, b_vec, _x_vec) = generate_solvable_system(SIZE, SPARSITY);
                let mut solver = FaerSparseSolver::new(SIZE).unwrap();

                for (idx, row) in a_mat.iter().enumerate() {
                    for (idy, val) in row.iter().enumerate() {
                        solver.insert_a(&(idx, idy, *val));
                    }
                }

                for (idx, entry) in b_vec.iter().enumerate() {
                    solver.insert_b(&(idx, *entry));
                }

                solver
            },
            |mut solver| {
                black_box(solver.solve().unwrap());
            },
            BatchSize::SmallInput,
        );
    });

    group.finish();
}

pub fn faer_sparse_op_solve(c: &mut Criterion) {
    let netlist = r#"
V1 in 0 5
R1 in out 1000
D1 out 0 DMOD
.model DMOD D (is=1e-14 n=1)
.op
"#;

    c.bench_function("FaerSparse::OP Newton hot loop (diode)", |b| {
        b.iter_batched(
            || {
                let sim = create_simulation_from_spice(netlist).unwrap();
                splice::sim::prepare_simulation(sim, false).unwrap()
            },
            |sim| {
                black_box(run_sim_with_results::<FaerSparseSolver>(sim).unwrap());
            },
            BatchSize::SmallInput,
        );
    });
}
