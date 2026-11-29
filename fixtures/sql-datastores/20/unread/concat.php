<?php
use PDO;

function f($pdo, $cond) {
    $pdo->query('SELECT * FROM t WHERE ' . $cond);
}
