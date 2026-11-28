<?php
use PDO;
use Illuminate\Support\Facades\DB;
// body
class Repo
{
    const ORDERS = 'SELECT id, total FROM orders WHERE customer_id = ?';

    public function load($pdo, $queue, $jobs, $http, $cache)
    {
        $pdo->query("SELECT * FROM customers WHERE id = 1");
        $pdo->prepare(self::ORDERS);
        $pdo->exec('INSERT INTO items (a, b) VALUES (1, 2)');
        $pdo->query(<<<SQL
            SELECT count(*) FROM stock
            SQL);
        DB::delete("DELETE FROM sessions WHERE expires < now()");
        $pdo->query("SELECT a.id FROM accounts a JOIN users u ON u.id = a.user_id");
        $pdo->prepare(
            "SELECT * FROM audit WHERE id = :id"
        );
        DB::select('select * from invoices');
        $queue->query("rebuild-index");
        $queue->exec("send mail");
        $jobs->prepare("nightly");
        $jobs->query("Select the next job to run");
        $jobs->exec("Update the dashboard");
        $jobs->prepare("Insert coin to play");
        $jobs->exec("With care now");
        $cache->delete("key");
    }
}
