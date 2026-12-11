export function leaf(x: number): number {
  return x + 1;
}

export function noLoop(x: number): number {
  return leaf(x);
}

export function singleLoop(items: number[]): number {
  let sum = 0;
  for (const item of items) {
    sum += leaf(item);
  }
  return sum;
}

export function nestedLoop(matrix: number[][]): number {
  let sum = 0;
  for (let i = 0; i < matrix.length; i++) {
    let j = 0;
    while (j < matrix[i].length) {
      sum += leaf(matrix[i][j]);
      j++;
    }
  }
  return sum;
}

export function lookalike(): string {
  // for (const item of items) { while (true) { leaf(item); } }
  /* do { leaf(1); } while (false); */
  return "for (let i = 0; i < 5; i++) { while (cond) { leaf(i); } }";
}
