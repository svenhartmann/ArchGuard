CREATE TABLE [dbo].[Order Items] (
  [Id] int NOT NULL,
  [Sku] nvarchar(50) NULL,
  CONSTRAINT [PK_Items] PRIMARY KEY ([Id])
)
GO
CREATE TABLE [dbo].[Shipments] (
  [Id] int NOT NULL PRIMARY KEY,
  [ItemId] int NOT NULL
)
GO
ALTER TABLE [dbo].[Shipments] ADD CONSTRAINT [FK_Ship_Item] FOREIGN KEY ([ItemId]) REFERENCES [dbo].[Order Items] ([Id])
GO
