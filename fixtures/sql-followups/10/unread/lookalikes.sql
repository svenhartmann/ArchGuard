-- lookalikes: none of these may be diagnosed
CREATE OR REPLACE VIEW v_ok AS SELECT id FROM base;
CREATE UNIQUE INDEX ix_u ON base (id);
CREATE MATERIALIZED VIEW mv_ok AS SELECT id FROM base;
CREATE TABLE fk_ok (id int, a int REFERENCES other.parent (id), b int REFERENCES "Parent Table" (id));
CREATE TABLE like_ok (LIKE base);
CREATE TABLE fulltext_index (id int);
CREATE TABLE view (id int);
CREATE TABLE index (id int);
CREATE PARTITION FUNCTION pf (int) AS RANGE LEFT FOR VALUES (1, 100);
CREATE SERVER index FOREIGN DATA WRAPPER w;
CREATE LOGIN index WITH PASSWORD = 'x';
