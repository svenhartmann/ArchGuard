CREATE TABLE [dbo].[orders] (Id int NOT NULL PRIMARY KEY);
GO
CREATE OR ALTER PROCEDURE [dbo].[usp_close] @id int AS
BEGIN
  UPDATE dbo.orders SET Id = @id;
  DELETE FROM dbo.orders;
END
GO
CREATE TABLE [dbo].[audit] (Id int NOT NULL PRIMARY KEY, Note nvarchar(10));
GO
CREATE TRIGGER dbo.trg_orders ON dbo.orders AFTER INSERT AS BEGIN SELECT 1; END
GO
CREATE VIEW dbo.v_orders AS SELECT Id FROM dbo.orders;
