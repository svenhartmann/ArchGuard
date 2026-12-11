def leaf(x):
    return x + 1


def no_loop(x):
    return leaf(x)


def single_loop(items):
    total = 0
    for item in items:
        total += leaf(item)
    return total


def nested_loop(matrix):
    total = 0
    for row in matrix:
        for cell in row:
            total += leaf(cell)
    return total


def comp_nested(matrix):
    return [leaf(cell) for row in matrix for cell in row]


def lookalike():
    # for item in items:
    #     while True:
    #         leaf(item)
    text = "for item in items:\n    while cond:\n        leaf(item)"
    return text
