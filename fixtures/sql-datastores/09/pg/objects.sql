CREATE TABLE app.orders (id int PRIMARY KEY, total int);
CREATE OR REPLACE VIEW app.big_orders AS SELECT o.id FROM app.orders o JOIN app.customers c ON c.id = o.id;
CREATE MATERIALIZED VIEW app.daily AS WITH x AS (SELECT * FROM app.orders) SELECT * FROM x;
CREATE UNIQUE INDEX orders_total_idx ON app.orders (total);
CREATE INDEX CONCURRENTLY IF NOT EXISTS idx2 ON ONLY app.orders (id);
CREATE FUNCTION app.total() RETURNS int AS $$ SELECT 1 $$ LANGUAGE sql;
CREATE PROCEDURE app.refresh() LANGUAGE sql AS $$ SELECT 1 $$;
CREATE TRIGGER trg AFTER INSERT ON app.orders FOR EACH ROW EXECUTE FUNCTION app.total();
