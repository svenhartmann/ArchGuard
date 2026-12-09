package demo;

public class Loops {
    int leaf(int x) {
        return x + 1;
    }

    int noLoop(int x) {
        return leaf(x);
    }

    int singleLoop(int[] items) {
        int sum = 0;
        for (int item : items) {
            sum += leaf(item);
        }
        return sum;
    }

    int nestedLoop(int[][] matrix) {
        int sum = 0;
        for (int i = 0; i < matrix.length; i++) {
            int j = 0;
            while (j < matrix[i].length) {
                sum += leaf(matrix[i][j]);
                j++;
            }
        }
        return sum;
    }

    String lookalike() {
        // for (int i = 0; i < 10; i++) { while (true) { leaf(i); } }
        /* do { leaf(1); } while (false); */
        return "for (int item : items) { while (cond) { leaf(item); } }";
    }
}
