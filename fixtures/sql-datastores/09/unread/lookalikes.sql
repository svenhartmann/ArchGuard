-- CREATE VIEW commented ON t
CREATE TABLE views (view int, trigger_name text);
CREATE PACKAGE BODY pkg IS FUNCTION inner_f RETURN int IS BEGIN RETURN 1; END; END;
INSERT INTO views VALUES ('CREATE VIEW quoted AS SELECT 1');
