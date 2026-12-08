// Interpolated table name -> must yield a `non_literal_table` gap, never a silent skip.
export function readDynamicTable(db: any, tableName: string) {
  return db.query(`SELECT * FROM ${tableName}`);
}
