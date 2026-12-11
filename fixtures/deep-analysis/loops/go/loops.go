package loops

func leaf(x int) int {
	return x + 1
}

func noLoop(x int) int {
	return leaf(x)
}

func singleLoop(items []int) int {
	sum := 0
	for _, item := range items {
		sum += leaf(item)
	}
	return sum
}

func nestedLoop(matrix [][]int) int {
	sum := 0
	for i := 0; i < len(matrix); i++ {
		for _, cell := range matrix[i] {
			sum += leaf(cell)
		}
	}
	return sum
}

func lookalike() string {
	// for i := 0; i < 10; i++ { leaf(i) }
	/* for _, item := range items { leaf(item) } */
	return "for i := 0; i < 5; i++ { for range items { leaf(i) } }"
}
