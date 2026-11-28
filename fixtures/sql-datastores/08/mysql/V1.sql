CREATE TABLE IF NOT EXISTS `shop`.`invoices` (
  `id` bigint NOT NULL AUTO_INCREMENT,
  `total` decimal(10,2),
  PRIMARY KEY (`id`)
);
