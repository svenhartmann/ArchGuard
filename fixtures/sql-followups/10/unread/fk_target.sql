-- head
CREATE TABLE child (id int, pid int, FOREIGN KEY (pid) REFERENCES "par$ent" (id));
