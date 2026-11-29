import { Pool } from "pg";

export async function f(pool: Pool) {
  await pool.query("SELECT FROM WHERE");
}
