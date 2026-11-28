CREATE TABLE IF NOT EXISTS public.customers (
  id integer PRIMARY KEY,
  email varchar(200) NOT NULL,
  note text
);

CREATE TABLE sales.orders (
  id integer NOT NULL,
  customer_id integer REFERENCES public.customers (id),
  PRIMARY KEY (id)
);

CREATE TABLE sales.order_lines (
  order_id integer NOT NULL,
  line integer NOT NULL
);

ALTER TABLE ONLY sales.order_lines
  ADD CONSTRAINT fk_lines_order FOREIGN KEY (order_id) REFERENCES sales.orders (id);
