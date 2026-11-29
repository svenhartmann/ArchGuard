<?php
use PDO;

function f($pdo, $t) {
    $pdo->query(sprintf('SELECT * FROM %s WHERE id = 1', $t));
}
