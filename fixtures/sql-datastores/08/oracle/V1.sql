CREATE TABLE app.accounts (
  id NUMBER(10) NOT NULL,
  owner VARCHAR2(100),
  CONSTRAINT pk_accounts PRIMARY KEY (id)
);
