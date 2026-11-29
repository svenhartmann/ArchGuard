package shop;

class Messages {
    void all() {
        scheduler.execute("Delete from history, then refresh");
        bus.query("Select all orders from the queue");
        cache.query("Delete from list");
        http.execute("DELETE /api/x");
        http.execute("UPDATE /orders/42 now");
        gateway.update("Update failed");
        gateway.update("Insert coin");
        cache.update("select the newest entries");
        scheduler.execute("Delete from cache when expired");
        http.query("update profile");
        map.update("key");
        executor.execute("job");
    }
}
