pub fn leaf(x: i32) -> i32 {
    x + 1
}

pub fn no_loop(x: i32) -> i32 {
    leaf(x)
}

pub fn single_loop(items: &[i32]) -> i32 {
    let mut sum = 0;
    for &item in items {
        sum += leaf(item);
    }
    sum
}

pub fn nested_loop(matrix: &[&[i32]]) -> i32 {
    let mut sum = 0;
    for row in matrix {
        for &cell in *row {
            sum += leaf(cell);
        }
    }
    sum
}

pub fn lookalike() -> &'static str {
    // for x in 0..10 { while true { loop { leaf(1); } } }
    /* for item in items { leaf(item); } */
    "for item in items { while cond { loop { leaf(item); } } }"
}
