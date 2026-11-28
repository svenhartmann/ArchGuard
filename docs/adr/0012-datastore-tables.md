# ADR 0012: Datastore tables from the services' own source

- **Status:** accepted
- **Date:** 2026-11-18

## Context

The service topology finds datastores from static configuration and reports
two services on the same datastore and database name as a *shared database*,
on the same server only as a *shared server*. Both say nothing about whether
the services touch the same data. Two services with their own tables in one
database are a deployment choice; two services writing the same table are a
coupling an architect wants to see. The README said "Tables are not
analyzed".

## Decision

1. `service_tables` (engine) reads the source below each service's build
   context, or its project directory when there is none. Files below another
   service nested in that directory, test paths and excluded directories
   (`target`, `node_modules`, `build`, …) do not count. It recognizes:
   - C# EF Core: `DbSet<T> Name` (table `Name` by convention), `[Table("x")]`,
     `.ToTable("x")` (both override the `DbSet` name of their entity) and
     migration `CreateTable(name: "x")`.
   - Java/Kotlin JPA and TypeScript TypeORM: `@Entity` classes, named by
     `@Table(name = "x")`, by the entity's own name argument, or by the class
     name in snake_case (Spring Boot's default naming). Spring Data
     repositories add nothing beyond their entities.
   - Python SQLAlchemy `__tablename__ = "x"`.
   - `CREATE TABLE` and `ALTER TABLE` in `.sql` files, which covers Flyway and
     Liquibase SQL migrations.
2. Names are lowercased without schema, quotes or brackets. A name that is not
   a literal (constant, variable, `${placeholder}`) is never guessed: it adds
   a diagnostic "Table name is not a literal" and marks the report incomplete.
3. `datastores.tables` lists each service's tables with file and line.
   A usage of a datastore with tables (not MongoDB, Redis, Cassandra,
   Elasticsearch, Neo4j, CouchDB) gets the service's tables in
   `usage.tables` only when it is the service's only such usage; with several,
   a diagnostic says the tables are not attributed.
4. A shared database whose services name a common table becomes scope `table`
   with `tables` listing the common ones. A shared database where every
   service has known tables, no gap, and no table repeats gets
   `disjoint_tables: true`. Otherwise the finding stays as before.
5. `archguard services` (text and JSON), the MCP `service_topology` tool
   (`shared_datastore_counts.table`, `totals.datastore_tables`) and the C4
   deployment and communication diagrams (datastore details, shown in the
   viewer and the desktop app) expose the result.

## Alternatives

- **Parse SQL queries and ORM calls** to find tables a service reads or
  writes. More precise about use, but query strings are often built at run
  time; the cost is a SQL parser per dialect. Rejected for now.
- **Use full language parsers** (Roslyn, javaparser) for entity mappings.
  More exact for unusual layouts, but the patterns above are literal and a
  text scan finds them without new dependencies.
- **Guess names from configuration** (`spring.jpa.properties`, environment
  variables). Rejected: a guessed table could create a false shared-table
  finding.

## Consequences

- A shared table is evidence from mappings and migrations, not proof of
  runtime access; a mapped table may be unused.
- Schemas are dropped, so `a.orders` and `b.orders` count as one table.
- Convention-based names (DbSet property, entity class) follow the default
  naming strategy; a custom naming strategy can produce different names.
- Liquibase XML/YAML changelogs, Django models and Go are not read; their
  services show no tables, and the finding then makes no table claim.

## History

- **2026-11-19:** Web viewer removed (user decision). The tables are
  shown by the desktop app and returned by `archguard services --format
  json` and MCP `service_topology`.
- **2026-11-28:** `.sql` files are read per statement with sqlparser (0.64),
  in the dialect of the service's only relational engine, otherwise generic.
  `ServiceTable` gains `schema`, `columns`, `primary_key` and `foreign_keys`
  (omitted from JSON when empty). `name` stays lowercase without schema. A
  statement sqlparser cannot read is a diagnostic with file and line; its
  table name still comes from the word scan. Shared tables: the schema counts
  only when both sides name one (`sales.items` and `items` are one table,
  `a.audit` and `b.audit` are two).
- **2026-11-28 (ticket 18):** String literals with SQL are read as table accesses
  (`datastores.accesses`: service, schema, table, mode `read` or `write`, evidence =
  line where the literal starts; omitted from JSON when empty). First reader: C#
  (`"…"`, `@"…"`, `"""…"""`, `$"…"`). Decision E4/E13, refined the same day after
  review: a literal never counts from the shape of its text (a sentence such as
  "Select a file from the list" parses as `SELECT a file FROM the list`). It counts
  only when sqlparser parses it completely as SELECT, INSERT, UPDATE, DELETE or MERGE
  (also behind `WITH`) with at least one table, and either
  (A) it sits in an SQL position: the argument of a known SQL API at the call's name
  position (the identifier before `(` after `.` or `new`, never a receiver or a
  variable), the first or a `sql:` / `commandText:` / `cmdText:` argument; or the
  initializer of a constant, local, field or property of the same file whose name is
  used as the first argument of such a call or in `CommandText = name` (one step, by
  identifier name, no flow analysis; such an initializer must start with a DML keyword
  or `WITH`); or
  (B) it starts with a DML keyword, parses, and ALL tables it names are listed in
  `datastores.tables` of some service (name without schema); one unknown table means no
  access and no diagnostic for that literal. Candidates keep only their tables, modes and
  line, at most 200 per file (counting named literals too); the file that reaches the limit
  gets one diagnostic ("More SQL-like strings than the limit of 200 in this file"), other
  files are unaffected.
  Outside (A) and (B) nothing is reported, and from text shape alone there is never an
  access nor a diagnostic. In an SQL position a literal that does not parse, is over
  16 KiB or nests too deep is "SQL string not read"; one built at run time (holes in
  `$"…"`, `+`) is "SQL string is built at run time" (at most 20 per file, then one
  line that more were left out). The dialect is the service's only relational engine,
  otherwise generic.
  Known SQL APIs for C# (each confirmed in the vendor source or docs):
  Dapper `SqlMapper` extension methods Query, QueryFirst, QueryFirstOrDefault,
  QuerySingle, QuerySingleOrDefault, QueryMultiple, QueryUnbufferedAsync, Execute,
  ExecuteScalar, ExecuteReader and the `…Async` forms, parameter `sql`, and
  `new CommandDefinition(commandText, …)`
  (https://github.com/DapperLib/Dapper, `Readme.md`, `Dapper/SqlMapper.cs`,
  `Dapper/SqlMapper.Async.cs`, `Dapper/CommandDefinition.cs`); ADO.NET
  `new <Type>(cmdText, …)` for an explicit list, no suffix pattern:
  SqlCommand (https://learn.microsoft.com/dotnet/api/microsoft.data.sqlclient.sqlcommand.-ctor and
  https://learn.microsoft.com/dotnet/api/system.data.sqlclient.sqlcommand.-ctor),
  OleDbCommand (https://learn.microsoft.com/dotnet/api/system.data.oledb.oledbcommand.-ctor),
  OdbcCommand (https://learn.microsoft.com/dotnet/api/system.data.odbc.odbccommand.-ctor),
  NpgsqlCommand (https://github.com/npgsql/npgsql, `src/Npgsql/NpgsqlCommand.cs`),
  MySqlCommand (https://github.com/mysql-net/MySqlConnector, `MySqlCommand.cs`),
  SqliteCommand (https://github.com/dotnet/efcore, `Microsoft.Data.Sqlite.Core/SqliteCommand.cs`).
  Not listed because not confirmed: OracleCommand, System.Data.SQLite `SQLiteCommand`,
  DB2Command; SnowflakeDbCommand takes its command text as the second argument. And
  `CommandText = …`, only as a member assignment or an object-initializer member
  (https://learn.microsoft.com/dotnet/api/system.data.common.dbcommand.commandtext);
  EF Core `FromSqlRaw`, `SqlQueryRaw`, `ExecuteSqlRaw(Async)` (string, `{0}` placeholders are
  parameters) and `FromSql`, `FromSqlInterpolated`, `SqlQuery`, `ExecuteSql(Async)`,
  `ExecuteSqlInterpolated(Async)` (`FormattableString`)
  (https://learn.microsoft.com/ef/core/querying/sql-queries,
  https://github.com/dotnet/efcore, `RelationalDatabaseFacadeExtensions.cs`).
  The holes of `$"…"` in the `FormattableString` methods are parameters by design, not
  run-time building: each is replaced by a parameter marker before parsing; in every
  other API a hole is run-time building. `{0}`-style placeholders count as parameters.
  Modes: the target of INSERT, UPDATE, DELETE, MERGE and `SELECT … INTO` is `write`
  (also behind `WITH`; T-SQL `UPDATE o … FROM orders o` and `DELETE o FROM orders o`
  resolve the alias to the table), every other table is `read`; CTE names, table
  functions, `#temp` and `@variable` are no tables; a table both read and written by one
  statement counts as written only.
  Procedure calls: a literal in an SQL position that is one identifier without
  whitespace (optionally schema-qualified, bracketed or quoted; brackets may hold spaces)
  or starts with `EXEC`, `EXECUTE` or `CALL` is a procedure call: no access, no
  diagnostic. `CommandType.StoredProcedure` is not read; the shape of the literal decides,
  so `Execute("orders")` is silent by design and `Execute("DELETE orders")` is parsed.
  Limits and known noise: only complete literals; same file only, one step; no data flow
  (a SQL text built elsewhere, a custom wrapper such as `_db.Run("…")` only through (B),
  i.e. only when it names a table known from entities, migrations or SQL files); ORM
  query builders and `sb.Append(…)` chains are not read; a literal that is prose in an
  SQL position (`Execute("Delete from cart?")`) is read as SQL or is the diagnostic "not
  read", because the name position says SQL; a
  `DELETE t WHERE …` without `FROM` is not read by sqlparser 0.64 (diagnostic); SQL-like
  strings outside (A) and (B) are silently not counted. Known false positive of (B):
  prose that is a complete statement over known tables only ("Delete from list" with a
  table `list`) counts as an access.
