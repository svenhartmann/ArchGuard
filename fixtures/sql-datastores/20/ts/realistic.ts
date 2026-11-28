import { Pool } from "pg";
import Database from 'better-sqlite3';
// body
const ORDERS = `SELECT id, total FROM orders WHERE customer_id = $1`;

export async function load(pool: Pool, db: Database, queue: Queue, jobs: Jobs, http: Http) {
  await pool.query("SELECT * FROM customers WHERE id = $1", [1]);
  await pool.query(ORDERS, [1]);
  await pool.query(
    `
    INSERT INTO items (a, b)
    VALUES ($1, $2)
  `,
    [1, 2],
  );
  db.prepare('UPDATE stock SET qty = qty - 1 WHERE sku = ?').run(1);
  db.exec("DELETE FROM sessions WHERE expires < now()");
  await pool.query<Row>("SELECT a.id FROM accounts a JOIN users u ON u.id = a.user_id");
  await pool.query(`SELECT * FROM audit WHERE id = 1`);
  await pool.query("SELECT * FROM invoices");
  queue.query("rebuild-index");
  queue.exec("send mail");
  jobs.prepare("nightly");
  jobs.query("Select the next job to run");
  jobs.exec("Update the dashboard");
  jobs.query("Insert coin to play");
  jobs.exec("With care now");
  http.query("/api/select_all");
}
