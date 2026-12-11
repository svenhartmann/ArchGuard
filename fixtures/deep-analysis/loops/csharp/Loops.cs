namespace Demo;

public class Loops
{
    public int Leaf(int x)
    {
        return x + 1;
    }

    public int NoLoop(int x)
    {
        return Leaf(x);
    }

    public int SingleLoop(int[] items)
    {
        int sum = 0;
        foreach (var item in items)
        {
            sum += Leaf(item);
        }
        return sum;
    }

    public int NestedLoop(int[][] matrix)
    {
        int sum = 0;
        for (int i = 0; i < matrix.Length; i++)
        {
            int j = 0;
            do
            {
                if (j < matrix[i].Length)
                {
                    sum += Leaf(matrix[i][j]);
                }
                j++;
            } while (j < matrix[i].Length);
        }
        return sum;
    }

    public string Lookalike()
    {
        // for (int i = 0; i < 10; i++) { while (true) { Leaf(i); } }
        /* foreach (var x in items) { do { Leaf(x); } while (false); } */
        return "for (int i = 0; i < 5; i++) { foreach (var x in items) { Leaf(x); } }";
    }
}
