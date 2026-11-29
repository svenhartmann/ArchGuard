import postgres from "postgres";
const sql = postgres();

export async function f(table: string) {
  await sql`SELECT * FROM ${sql(table)} WHERE id = 1`;
}
