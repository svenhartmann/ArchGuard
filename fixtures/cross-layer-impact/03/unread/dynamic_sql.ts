// Dynamic SQL built at run time -> must yield a `dynamic_sql` gap, never a silent skip.
export function loadOrder(db: any, filter: string) {
  const sql = "SELECT * FROM orders WHERE " + filter;
  return db.query(sql);
}
