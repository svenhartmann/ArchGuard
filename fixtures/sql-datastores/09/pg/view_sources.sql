CREATE VIEW app.deep AS
WITH c AS (SELECT * FROM t_cte)
SELECT (SELECT max(z) FROM t_scalar) AS m, d.id
FROM t1
JOIN t2 ON t2.id = t1.id AND t2.k IN (SELECT k FROM t_on)
JOIN (SELECT id FROM t_derived) d ON d.id = t1.id
JOIN c ON c.id = t1.id
WHERE t1.x IN (SELECT x FROM t_in) AND EXISTS (SELECT 1 FROM t_exists)
UNION SELECT id FROM t_union;
