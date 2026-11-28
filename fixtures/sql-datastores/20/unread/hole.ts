import { Pool } from "pg";

export async function f(pool: Pool, table: string) {
  await pool.query(`SELECT * FROM ${table} WHERE id = 1`);
}
