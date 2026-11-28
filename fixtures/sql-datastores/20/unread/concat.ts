import { Pool } from "pg";

export async function f(pool: Pool, cond: string) {
  await pool.query("SELECT * FROM t WHERE " + cond);
}
