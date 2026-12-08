CREATE TABLE customers (
    id INT PRIMARY KEY,
    email TEXT NOT NULL,
    iban TEXT,
    email_template_id INT,
    email_count INT,
    is_email_verified BOOLEAN,
    ssn_enabled BOOLEAN,
    iban_format TEXT,
    birth_year_bucket INT,
    phone_country_code TEXT
);
