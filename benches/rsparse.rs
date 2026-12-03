#![cfg(feature = "bench-internals")]

use std::hint::black_box;

use criterion::{BatchSize, Criterion};

use splice::bench_prelude::*;

pub fn rsparse_insert_a_benchmark(c: &mut Criterion) {
    let mut solver = RSparseSolver::new(3).unwrap();

    let mut values = Vec::new();
    for val in 0..10 {
        let row = val % 3;
        let col = (10 - val) % 3;
        values.push((row, col, val as Numeric));
    }

    c.bench_function("Rsparse::insert a", |b| {
        b.iter(|| {
            for value in values.iter() {
                solver.insert_a(value);
                black_box(());
            }
        });
    });
}

pub fn rsparse_insert_b_benchmark(c: &mut Criterion) {
    let mut solver = RSparseSolver::new(3).unwrap();

    let mut values = Vec::new();
    for val in 0..10 {
        let row = val % 3;
        values.push((row, val as Numeric));
    }

    c.bench_function("Rsparse::insert b", |b| {
        b.iter(|| {
            for value in values.iter() {
                solver.insert_b(value);
                black_box(());
            }
        });
    });
}

pub fn rsparse_insert_a_1000_benchmark(c: &mut Criterion) {
    let mut solver = RSparseSolver::new(1000).unwrap();

    let mut values = Vec::new();
    for val in 0..1000 {
        let row = val % 1000;
        let col = (1000 - val) % 1000;
        values.push((row, col, val as Numeric));
    }

    c.bench_function("Rsparse::insert a 10k", |b| {
        b.iter(|| {
            for value in values.iter() {
                solver.insert_a(value);
                black_box(());
            }
        });
    });
}

pub fn rsparse_solve(c: &mut Criterion) {
    let mut group = c.benchmark_group("Rsparse::solve");

    group.bench_function("Rsparse::solve random n=10,s=0.5 system", |b| {
        const SIZE: usize = 10;
        const SPARSITY: Numeric = 0.5;

        b.iter_batched(
            || {
                let (a_mat, b_vec, _x_vec) = generate_solvable_system(SIZE, SPARSITY);
                let mut solver = RSparseSolver::new(SIZE).unwrap();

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

    group.bench_function("Rsparse::solve random n=100,s=0.1 system", |b| {
        const SIZE: usize = 100;
        const SPARSITY: Numeric = 0.1;

        b.iter_batched(
            || {
                let (a_mat, b_vec, _x_vec) = generate_solvable_system(SIZE, SPARSITY);
                let mut solver = RSparseSolver::new(SIZE).unwrap();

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

pub fn nalgebra_update(c: &mut Criterion) {
    let mut group = c.benchmark_group("Rsparse::update");

    group.bench_function("Rsparse::update n=10", |b| {
        const SIZE: usize = 10;

        b.iter_batched(
            || {
                let mut solver = RSparseSolver::new(SIZE).unwrap();
                for idx in 0..SIZE {
                    let row = idx;
                    let col = SIZE - idx;
                    let val = (idx % 10) as Numeric;

                    solver.insert_a(&(row, col, val));
                }
                solver
            },
            |mut solver| {
                solver.update_from_hashmap();
                black_box(());
            },
            BatchSize::SmallInput,
        );
    });

    group.bench_function("Rsparse::update n=100", |b| {
        const SIZE: usize = 100;

        b.iter_batched(
            || {
                let mut solver = RSparseSolver::new(SIZE).unwrap();
                for idx in 0..SIZE {
                    let row = idx;
                    let col = SIZE - idx;
                    let val = (idx % 10) as Numeric;

                    solver.insert_a(&(row, col, val));
                }
                solver
            },
            |mut solver| {
                solver.update_from_hashmap();
                black_box(());
            },
            BatchSize::SmallInput,
        );
    });

    group.bench_function("Rsparse::update n=1000", |b| {
        const SIZE: usize = 10;

        b.iter_batched(
            || {
                let mut solver = RSparseSolver::new(SIZE).unwrap();
                for idx in 0..SIZE {
                    let row = idx;
                    let col = SIZE - idx;
                    let val = (idx % 10) as Numeric;

                    solver.insert_a(&(row, col, val));
                }
                solver
            },
            |mut solver| {
                solver.update_from_hashmap();
                black_box(());
            },
            BatchSize::SmallInput,
        );
    });

    group.finish();
}
